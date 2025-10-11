//! GitHub Repository Search Operation
//!
//! This module provides comprehensive GitHub repository search functionality
//! with local analysis, caching, and quality metrics.

use std::{
    collections::HashMap,
    fmt,
    fs::Metadata,
    path::Path,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use lazy_static::lazy_static;
use lru::LruCache;
use octocrab::{
    models::{repos::Commit, Repository, RepositorySearchResult},
    Octocrab,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use thiserror::Error;
use tokio::sync::mpsc::{self, Receiver};
use tokio::sync::{Mutex, RwLock, Semaphore};
use tokio::time::sleep;
use tokio_stream::wrappers::ReceiverStream;
use tracing::{error, info, warn};

use gix::{
    remote,
    Repository as GixRepository,
};

use crate::async_task::{AsyncStream, AsyncTask};

/// Configuration for search operations
#[derive(Debug, Clone)]
pub struct SearchConfig {
    pub cache_capacity: usize,
    pub concurrency_limit: usize,
    pub max_file_size: usize,
    pub max_repo_size: u64,
    pub fetch_timeout: Duration,
    pub api_timeout: Duration,
    pub rate_limit_buffer: u32,
    pub cache_ttl: Duration,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            cache_capacity: 1000,
            concurrency_limit: 10,
            max_file_size: 1_048_576, // 1MB
            max_repo_size: 1_073_741_824, // 1GB
            fetch_timeout: Duration::from_secs(30),
            api_timeout: Duration::from_secs(10),
            rate_limit_buffer: 100,
            cache_ttl: Duration::from_secs(3600), // 1 hour
        }
    }
}

/// Comprehensive error handling for search operations
#[derive(Error, Debug)]
pub enum SearchError {
    #[error("GitHub API error: {0}")]
    ApiError(String),

    #[error("Local analysis error: {0}")]
    LocalAnalysisError(String),

    #[error("Rate limit exceeded. Remaining: {remaining}, Reset time: {reset_time}")]
    RateLimitExceeded { remaining: u32, reset_time: DateTime<Utc> },

    #[error("Invalid query or missing repository info: {details}")]
    InvalidQuery { details: String },

    #[error("Resource limit exceeded. Resource: {resource}, Limit: {limit}")]
    ResourceLimitExceeded { resource: String, limit: String },

    #[error("No search results found for query: {query}")]
    NoResults { query: String },

    #[error("Operation timed out: {operation} after {duration:?}")]
    TimeoutError { operation: String, duration: Duration },

    #[error("Authentication failed")]
    AuthenticationError,

    #[error("Access denied to repository: {repo}")]
    AccessDenied { repo: String },

    #[error("Configuration error: {0}")]
    ConfigError(String),
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApiError(msg) => write!(f, "GitHub API error: {}", msg),
            Self::LocalAnalysisError(msg) => write!(f, "Local analysis error: {}", msg),
            Self::RateLimitExceeded { remaining, reset_time } => {
                write!(f, "Rate limit exceeded. Remaining: {}, Reset: {}", remaining, reset_time)
            }
            Self::InvalidQuery { details } => write!(f, "Invalid query: {}", details),
            Self::ResourceLimitExceeded { resource, limit } => {
                write!(f, "Resource limit exceeded: {} > {}", resource, limit)
            }
            Self::NoResults { query } => write!(f, "No results for: {}", query),
            Self::TimeoutError { operation, duration } => {
                write!(f, "Timeout in {}: {:?}", operation, duration)
            }
            Self::AuthenticationError => write!(f, "Authentication failed"),
            Self::AccessDenied { repo } => write!(f, "Access denied: {}", repo),
            Self::ConfigError(msg) => write!(f, "Configuration error: {}", msg),
        }
    }
}

type SearchResult<T> = Result<T, SearchError>;

/// Input query parameters following the protocol specification
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct SearchQuery {
    pub terms: Vec<String>,
    pub language: Option<String>,
    pub min_stars: u32,
    pub license: Option<String>,
    pub created_after: Option<DateTime<Utc>>,
    pub pushed_after: Option<DateTime<Utc>>,
    pub topic: Option<String>,
    pub user: Option<String>,
    pub org: Option<String>,
    pub exclude_forks: bool,
    pub exclude_archived: bool,
}

/// Composite output of the search
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Output {
    pub status: String,
    pub results: Vec<RepositoryResult>,
    pub metadata: MetadataInfo,
    pub errors: Vec<String>,
}

/// Search metadata and statistics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct MetadataInfo {
    pub total_results: u32,
    pub cache_hit_rate: f32,
    pub processing_time_ms: u128,
    pub api_rate_limit_remaining: u32,
    pub partial_results: bool,
}

/// Comprehensive repository analysis result
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RepositoryResult {
    pub name: String,
    pub full_name: String,
    pub url: String,
    pub clone_url: String,
    pub description: Option<String>,
    pub stars: u32,
    pub forks: u32,
    pub watchers: u32,
    pub language: Option<String>,
    pub topics: Vec<String>,
    pub license: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub pushed_at: DateTime<Utc>,
    pub size_kb: u32,
    pub quality_metrics: QualityMetrics,
    pub activity_metrics: Option<ActivityMetrics>,
    pub local_metrics: Option<LocalMetrics>,
    pub errors: Vec<String>,
}

/// Quality scoring metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct QualityMetrics {
    pub overall_score: f32,
    pub api_score: f32,
    pub local_score: f32,
    pub popularity_score: f32,
    pub maintenance_score: f32,
    pub documentation_score: f32,
    pub security_score: f32,
}

/// Repository activity and engagement metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ActivityMetrics {
    pub commits_last_month: u32,
    pub commits_last_6_months: u32,
    pub commits_last_year: u32,
    pub last_commit: String,
    pub last_commit_date: DateTime<Utc>,
    pub contributors_count: u32,
    pub active_contributors_last_3_months: u32,
    pub pull_requests_merged_last_month: u32,
    pub issues_closed_last_month: u32,
    pub release_frequency: String,
    pub latest_release: Option<String>,
}

/// Local code analysis metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct LocalMetrics {
    pub readme_quality: ReadmeMetrics,
    pub code_quality: CodeQualityMetrics,
    pub test_metrics: TestMetrics,
    pub ci_cd_metrics: CiCdMetrics,
    pub documentation_metrics: DocumentationMetrics,
    pub security_metrics: SecurityMetrics,
    pub dependency_metrics: DependencyMetrics,
    pub structure_metrics: StructureMetrics,
}

/// README file quality analysis
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct ReadmeMetrics {
    pub exists: bool,
    pub length: u32,
    pub sections_count: u32,
    pub code_blocks_count: u32,
    pub links_count: u32,
    pub images_count: u32,
    pub badges_count: u32,
    pub table_of_contents: bool,
    pub installation_instructions: bool,
    pub usage_examples: bool,
    pub api_documentation: bool,
    pub license_mentioned: bool,
    pub contributing_guidelines: bool,
    pub quality_score: f32,
}

/// Code quality and complexity metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct CodeQualityMetrics {
    pub total_lines: u32,
    pub code_lines: u32,
    pub comment_lines: u32,
    pub blank_lines: u32,
    pub comment_ratio: f32,
    pub average_function_length: f32,
    pub cyclomatic_complexity: f32,
    pub duplicate_code_ratio: f32,
    pub files_count: u32,
    pub languages: HashMap<String, u32>,
}

/// Testing coverage and framework metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct TestMetrics {
    pub has_tests: bool,
    pub test_files_count: u32,
    pub test_lines: u32,
    pub test_coverage_estimate: f32,
    pub test_frameworks: Vec<String>,
    pub integration_tests: bool,
    pub unit_tests: bool,
    pub e2e_tests: bool,
    pub benchmark_tests: bool,
    pub test_to_code_ratio: f32,
}

/// CI/CD pipeline and automation metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct CiCdMetrics {
    pub has_ci: bool,
    pub ci_providers: Vec<String>,
    pub workflow_files: u32,
    pub build_status: String,
    pub test_automation: bool,
    pub deployment_automation: bool,
    pub code_quality_checks: bool,
    pub security_scanning: bool,
    pub dependency_updates: bool,
    pub release_automation: bool,
}

/// Documentation completeness metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DocumentationMetrics {
    pub has_docs_folder: bool,
    pub docs_files_count: u32,
    pub api_docs_generated: bool,
    pub changelog_exists: bool,
    pub contributing_guide: bool,
    pub code_of_conduct: bool,
    pub issue_templates: bool,
    pub pr_templates: bool,
    pub wiki_pages: u32,
}

/// Security practices and vulnerability metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct SecurityMetrics {
    pub security_policy: bool,
    pub vulnerability_disclosure: bool,
    pub dependency_scanning: bool,
    pub secrets_scanning: bool,
    pub signed_commits_ratio: f32,
    pub security_advisories: u32,
    pub cve_references: u32,
    pub license_compatibility: bool,
}

/// Dependency management and freshness metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DependencyMetrics {
    pub total_dependencies: u32,
    pub direct_dependencies: u32,
    pub dev_dependencies: u32,
    pub outdated_dependencies: u32,
    pub vulnerable_dependencies: u32,
    pub dependency_freshness_score: f32,
    pub package_managers: Vec<String>,
    pub lock_files_present: bool,
}

/// Project structure and organization metrics
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct StructureMetrics {
    pub root_files: Vec<String>,
    pub directory_structure_score: f32,
    pub follows_conventions: bool,
    pub modular_structure: bool,
    pub separation_of_concerns: bool,
    pub configuration_externalized: bool,
}

/// Cache entry with expiration tracking
struct RepoCacheEntry {
    result: RepositoryResult,
    commit_hash: String,
    cached_at: DateTime<Utc>,
}

impl RepoCacheEntry {
    fn is_expired(&self, ttl: Duration) -> bool {
        Utc::now() - self.cached_at > chrono::Duration::from_std(ttl).unwrap_or_default()
    }
}

/// LRU cache with TTL support
struct SearchCache {
    lru: LruCache<String, RepoCacheEntry>,
    ttl: Duration,
}

impl SearchCache {
    fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            lru: LruCache::new(capacity),
            ttl,
        }
    }

    fn get_if_valid(&mut self, key: &str, current_sha: &str) -> Option<RepositoryResult> {
        if let Some(entry) = self.lru.get(key) {
            if !entry.is_expired(self.ttl) && entry.commit_hash == current_sha {
                return Some(entry.result.clone());
            }
        }
        None
    }

    fn put(&mut self, key: String, result: RepositoryResult, commit_hash: String) {
        let entry = RepoCacheEntry {
            result,
            commit_hash,
            cached_at: Utc::now(),
        };
        self.lru.put(key, entry);
    }

    fn cache_stats(&self) -> (usize, usize) {
        (self.lru.len(), self.lru.cap())
    }

    fn cleanup_expired(&mut self) {
        let expired_keys: Vec<String> = self
            .lru
            .iter()
            .filter(|(_, entry)| entry.is_expired(self.ttl))
            .map(|(key, _)| key.clone())
            .collect();

        for key in expired_keys {
            self.lru.pop(&key);
        }
    }
}

/// Streaming search session
pub struct SearchSession {
    inner: ReceiverStream<SearchResult<Output>>,
}

impl SearchSession {
    fn new(rx: Receiver<SearchResult<Output>>) -> Self {
        Self {
            inner: ReceiverStream::new(rx),
        }
    }
}

impl Stream for SearchSession {
    type Item = SearchResult<Output>;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

/// Search provider trait
pub trait SearchProvider: Send + Sync + 'static {
    fn search(&self, query: SearchQuery) -> SearchSession;
    fn search_with_config(&self, query: SearchQuery, config: SearchConfig) -> SearchSession;
}

/// Main GitHub search implementation
pub struct GithubSearch {
    octocrab: Arc<Octocrab>,
    cache: Arc<Mutex<SearchCache>>,
    concurrency: Arc<Semaphore>,
    token: String,
    config: SearchConfig,
    rate_limiter: Arc<RwLock<RateLimiter>>,
}

/// Rate limiting support
struct RateLimiter {
    remaining: u32,
    reset_time: DateTime<Utc>,
    last_check: DateTime<Utc>,
}

impl RateLimiter {
    fn new() -> Self {
        Self {
            remaining: 5000,
            reset_time: Utc::now() + chrono::Duration::hours(1),
            last_check: Utc::now(),
        }
    }

    fn update(&mut self, remaining: u32, reset_time: DateTime<Utc>) {
        self.remaining = remaining;
        self.reset_time = reset_time;
        self.last_check = Utc::now();
    }

    fn can_make_request(&self) -> bool {
        self.remaining > 0 || Utc::now() > self.reset_time
    }

    async fn wait_if_needed(&self, buffer: u32) -> SearchResult<()> {
        if self.remaining <= buffer && Utc::now() < self.reset_time {
            let wait_time = (self.reset_time - Utc::now()).to_std()
                .unwrap_or(Duration::from_secs(60));

            if wait_time > Duration::from_secs(300) {
                return Err(SearchError::RateLimitExceeded {
                    remaining: self.remaining,
                    reset_time: self.reset_time,
                });
            }

            info!("Rate limit approaching, waiting {:?}", wait_time);
            sleep(wait_time).await;
        }
        Ok(())
    }
}

impl GithubSearch {
    /// Creates a new GithubSearch instance with the given configuration
    pub fn new(token: String) -> SearchResult<Self> {
        Self::with_config(token, SearchConfig::default())
    }

    pub fn with_config(token: String, config: SearchConfig) -> SearchResult<Self> {
        let oc = Octocrab::builder()
            .personal_token(token.clone())
            .build()
            .map_err(|e| SearchError::ApiError(e.to_string()))?;

        Ok(Self {
            octocrab: Arc::new(oc),
            cache: Arc::new(Mutex::new(SearchCache::new(config.cache_capacity, config.cache_ttl))),
            concurrency: Arc::new(Semaphore::new(config.concurrency_limit)),
            token,
            config,
            rate_limiter: Arc::new(RwLock::new(RateLimiter::new())),
        })
    }

    /// Orchestrates the entire search operation
    async fn run_search(
        query: SearchQuery,
        octocrab: Arc<Octocrab>,
        cache: Arc<Mutex<SearchCache>>,
        concurrency: Arc<Semaphore>,
        token: String,
        config: SearchConfig,
        rate_limiter: Arc<RwLock<RateLimiter>>,
    ) -> SearchResult<Output> {
        let start_time = std::time::Instant::now();
        let mut errors = Vec::new();

        // Cleanup expired cache entries
        {
            let mut c = cache.lock().await;
            c.cleanup_expired();
        }

        let (repos, total_results, rate_limit_remaining) =
            Self::fetch_repos(&octocrab, &query, &config, &rate_limiter).await?;

        if repos.is_empty() {
            return Err(SearchError::NoResults { query: query.terms.join(" ") });
        }

        // Limit to top 10
        let top_repos = repos.into_iter().take(10).collect::<Vec<_>>();

        // Analyze repositories
        let (results, analysis_errors) = Self::analyze_all(
            top_repos,
            octocrab.clone(),
            cache.clone(),
            concurrency,
            token.clone(),
            config.clone(),
            rate_limiter.clone()
        ).await?;

        errors.extend(analysis_errors);

        // Calculate cache hit rate
        let cache_hits = {
            let c = cache.lock().await;
            results.iter()
                .filter(|r| c.lru.contains_key(&r.full_name))
                .count()
        };
        let cache_hit_rate = if results.is_empty() { 0.0 } else {
            cache_hits as f32 / results.len() as f32
        };

        // Update cache with new results
        {
            let mut c = cache.lock().await;
            for r in &results {
                let last_sha = r.activity_metrics.as_ref()
                    .map(|a| a.last_commit.clone())
                    .unwrap_or_default();
                c.put(r.full_name.clone(), r.clone(), last_sha);
            }
        }

        let processing_time = start_time.elapsed().as_millis();

        Ok(Output {
            status: if errors.is_empty() { "success".to_string() } else { "partial".to_string() },
            results,
            metadata: MetadataInfo {
                total_results,
                cache_hit_rate,
                processing_time_ms: processing_time,
                api_rate_limit_remaining: rate_limit_remaining,
                partial_results: !errors.is_empty(),
            },
            errors,
        })
    }

    /// Fetches repositories from GitHub based on query parameters
    async fn fetch_repos(
        oc: &Octocrab,
        query: &SearchQuery,
        config: &SearchConfig,
        rate_limiter: &Arc<RwLock<RateLimiter>>,
    ) -> SearchResult<(Vec<Repository>, u32, u32)> {
        // Check rate limit before making request
        {
            let limiter = rate_limiter.read().await;
            limiter.wait_if_needed(config.rate_limit_buffer).await?;
        }

        let mut search_terms = query.terms.join(" ");

        // Add filters to search query
        if let Some(lang) = &query.language {
            search_terms.push_str(&format!(" language:{}", lang));
        }

        if let Some(license) = &query.license {
            search_terms.push_str(&format!(" license:{}", license));
        }

        if query.min_stars > 0 {
            search_terms.push_str(&format!(" stars:>={}", query.min_stars));
        }

        if let Some(created_after) = &query.created_after {
            search_terms.push_str(&format!(" created:>{}", created_after.format("%Y-%m-%d")));
        }

        if let Some(pushed_after) = &query.pushed_after {
            search_terms.push_str(&format!(" pushed:>{}", pushed_after.format("%Y-%m-%d")));
        }

        if let Some(topic) = &query.topic {
            search_terms.push_str(&format!(" topic:{}", topic));
        }

        if let Some(user) = &query.user {
            search_terms.push_str(&format!(" user:{}", user));
        }

        if let Some(org) = &query.org {
            search_terms.push_str(&format!(" org:{}", org));
        }

        if query.exclude_forks {
            search_terms.push_str(" fork:false");
        }

        if query.exclude_archived {
            search_terms.push_str(" archived:false");
        }

        let search_future = oc
            .search()
            .repositories(&search_terms)
            .sort("stars")
            .order("desc")
            .per_page(100)
            .send();

        let search_resp = tokio::time::timeout(config.api_timeout, search_future)
            .await
            .map_err(|_| SearchError::TimeoutError {
                operation: "repository_search".to_string(),
                duration: config.api_timeout,
            })?
            .map_err(|e| SearchError::ApiError(e.to_string()))?;

        // Update rate limiter if headers are available
        if let Some(remaining_header) = search_resp.headers().get("x-ratelimit-remaining") {
            if let Ok(remaining_str) = remaining_header.to_str() {
                if let Ok(remaining) = remaining_str.parse::<u32>() {
                    let mut limiter = rate_limiter.write().await;
                    let reset_time = Utc::now() + chrono::Duration::hours(1); // Default fallback
                    limiter.update(remaining, reset_time);
                }
            }
        }

        let repos = search_resp.items;
        let total = search_resp.total_count.unwrap_or(0);
        let rate_limit_remaining = search_resp.headers()
            .get("x-ratelimit-remaining")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);

        Ok((repos, total, rate_limit_remaining))
    }

    /// Analyzes all repositories in parallel
    async fn analyze_all(
        repos: Vec<Repository>,
        octocrab: Arc<Octocrab>,
        cache: Arc<Mutex<SearchCache>>,
        concurrency: Arc<Semaphore>,
        token: String,
        config: SearchConfig,
        rate_limiter: Arc<RwLock<RateLimiter>>,
    ) -> SearchResult<(Vec<RepositoryResult>, Vec<String>)> {
        let mut results = Vec::new();
        let mut errors = Vec::new();

        for repo in repos {
            let permit = concurrency.acquire().await
                .map_err(|_| SearchError::LocalAnalysisError("Concurrency limit reached".to_string()))?;

            let octocrab_clone = octocrab.clone();
            let cache_clone = cache.clone();
            let token_clone = token.clone();
            let config_clone = config.clone();
            let rate_limiter_clone = rate_limiter.clone();

            let analysis_result = Self::analyze_repo(
                octocrab_clone,
                cache_clone,
                repo,
                token_clone,
                config_clone,
                rate_limiter_clone,
            ).await;

            drop(permit);

            match analysis_result {
                Ok(result) => results.push(result),
                Err(e) => errors.push(e.to_string()),
            }
        }

        Ok((results, errors))
    }

    /// Analyzes a single repository with caching
    async fn analyze_repo(
        octocrab: Arc<Octocrab>,
        cache: Arc<Mutex<SearchCache>>,
        repo: Repository,
        token: String,
        config: SearchConfig,
        rate_limiter: Arc<RwLock<RateLimiter>>,
    ) -> SearchResult<RepositoryResult> {
        let repo_name = repo.full_name.as_deref().unwrap_or("unknown");
        let url = repo.clone_url.as_deref().unwrap_or("");
        let stars = repo.stargazers_count.unwrap_or(0) as u32;

        // Extract owner safely - repository must have owner to fetch commits
        let owner_login = repo.owner
            .as_ref()
            .ok_or_else(|| SearchError::InvalidQuery {
                details: format!(
                    "Repository '{}' has no owner information - cannot fetch commits",
                    repo_name
                )
            })?
            .login
            .as_str();

        // Get latest commit
        let commits_resp = octocrab
            .repos(owner_login, &repo.name)
            .list_commits()
            .per_page(1)
            .send()
            .await
            .map_err(|e| SearchError::ApiError(e.to_string()))?;

        let latest_sha = commits_resp.items
            .first()
            .map(|c| c.sha.clone())
            .unwrap_or_default();

        // Check cache
        {
            let mut c = cache.lock().await;
            if let Some(found) = c.get_if_valid(repo_name, &latest_sha) {
                info!("Cache hit for {}", repo_name);
                return Ok(found);
            }
        }

        // Compute activity metrics
        let activity = Self::compute_activity(&commits_resp.items).await;

        // Compute API metrics
        let (api_score, _) = Self::compute_api_metrics(&repo, &activity);

        // Perform local analysis
        let local_scores = Self::local_analysis(repo_name, url, &latest_sha, &token, &config).await?;

        // Combine scores
        let overall_score = 0.7 * api_score + 0.3 * local_scores.overall_local;

        let result = RepositoryResult {
            name: repo.name.clone(),
            full_name: repo_name.to_string(),
            url: repo.html_url.as_deref().unwrap_or("").to_string(),
            clone_url: url.to_string(),
            description: repo.description,
            stars,
            forks: repo.forks_count.unwrap_or(0) as u32,
            watchers: repo.watchers_count.unwrap_or(0) as u32,
            language: repo.language,
            topics: repo.topics.unwrap_or_default(),
            license: repo.license.map(|l| l.name),
            created_at: repo.created_at.unwrap_or_else(|| Utc::now()),
            updated_at: repo.updated_at.unwrap_or_else(|| Utc::now()),
            pushed_at: repo.pushed_at.unwrap_or_else(|| Utc::now()),
            size_kb: repo.size.unwrap_or(0) as u32,
            quality_metrics: QualityMetrics {
                overall_score,
                api_score,
                local_score: local_scores.overall_local,
                popularity_score: local_scores.readme_score,
                maintenance_score: local_scores.coverage_score,
                documentation_score: local_scores.readme_score,
                security_score: 0.5, // Default value
            },
            activity_metrics: activity,
            local_metrics: None, // Simplified for now
            errors: vec![],
        };

        Ok(result)
    }

    /// Computes activity metrics from commit history
    async fn compute_activity(commits: &[Commit]) -> Option<ActivityMetrics> {
        if commits.is_empty() {
            return None;
        }

        let last_commit = &commits[0];

        Some(ActivityMetrics {
            commits_last_month: commits.len() as u32,
            commits_last_6_months: commits.len() as u32,
            commits_last_year: commits.len() as u32,
            last_commit: last_commit.sha.clone(),
            last_commit_date: last_commit.commit.author.date,
            contributors_count: 1, // Simplified
            active_contributors_last_3_months: 1,
            pull_requests_merged_last_month: 0,
            issues_closed_last_month: 0,
            release_frequency: "unknown".to_string(),
            latest_release: None,
        })
    }
}
