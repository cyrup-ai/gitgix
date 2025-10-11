//! GitHub Repository Search Operation
//!
//! This module provides comprehensive GitHub repository search functionality
//! with local analysis, caching, and quality metrics.

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    num::NonZeroUsize,
    path::Path,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use chrono::{DateTime, Utc};
use futures::Stream;
use lazy_static::lazy_static;
use lru::LruCache;
use octocrab::{
    models::{Repository, repos::RepoCommit},
    Octocrab,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use thiserror::Error;
use tokio::sync::mpsc::Receiver;
use tokio::sync::{Mutex, RwLock, Semaphore};
use tokio::time::sleep;
use tokio_stream::wrappers::ReceiverStream;
use tracing::{error, info, warn};

use serde_json::Value as JsonValue;
use toml::Value as TomlValue;
use walkdir::WalkDir;
use std::sync::atomic::AtomicBool;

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
#[allow(dead_code)]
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

/// Internal helper struct for local analysis scores
#[allow(dead_code)]
struct LocalScores {
    overall_local: f32,
    readme_score: f32,
    coverage_score: f32,
    metrics: Option<LocalMetrics>,
}

/// LRU cache with TTL support
#[allow(dead_code)]
struct SearchCache {
    lru: LruCache<String, RepoCacheEntry>,
    ttl: Duration,
}

impl SearchCache {
    fn new(capacity: usize, ttl: Duration) -> Self {
        // Ensure capacity is at least 1 to create valid NonZeroUsize
        // SAFETY: capacity.max(1) is always >= 1, so this is guaranteed to be safe
        let non_zero_capacity = unsafe { NonZeroUsize::new_unchecked(capacity.max(1)) };
        Self {
            lru: LruCache::new(non_zero_capacity),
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

    #[allow(dead_code)]
    fn cache_stats(&self) -> (usize, usize) {
        (self.lru.len(), self.lru.cap().get())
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
    #[allow(dead_code)]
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
#[allow(dead_code)]
pub struct GithubSearch {
    octocrab: Arc<Octocrab>,
    cache: Arc<Mutex<SearchCache>>,
    concurrency: Arc<Semaphore>,
    token: String,
    config: SearchConfig,
    rate_limiter: Arc<RwLock<RateLimiter>>,
}

/// Rate limiting support
#[allow(dead_code)]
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

    #[allow(dead_code)]
    fn update(&mut self, remaining: u32, reset_time: DateTime<Utc>) {
        self.remaining = remaining;
        self.reset_time = reset_time;
        self.last_check = Utc::now();
    }

    #[allow(dead_code)]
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
                .filter(|r| c.lru.contains(&r.full_name))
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

        // Get rate limit info from the rate limit API and update the limiter
        let rate_limit_remaining = match oc.ratelimit().get().await {
            Ok(rate_limit) => {
                let remaining = rate_limit.resources.search.remaining as u32;
                let reset_timestamp = rate_limit.resources.search.reset;
                let reset_time = DateTime::from_timestamp(reset_timestamp as i64, 0)
                    .unwrap_or_else(|| Utc::now() + chrono::Duration::hours(1));
                
                // Update the rate limiter with fresh data
                {
                    let mut limiter = rate_limiter.write().await;
                    limiter.update(remaining, reset_time);
                }
                
                remaining
            },
            Err(_) => 5000, // Default fallback if rate limit check fails
        };

        let repos = search_resp.items;
        let total = search_resp.total_count.unwrap_or(0) as u32;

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
        _token: String,
        _config: SearchConfig,
        _rate_limiter: Arc<RwLock<RateLimiter>>,
    ) -> SearchResult<RepositoryResult> {
        let repo_name = repo.full_name.as_deref().unwrap_or("unknown");
        let url = repo.clone_url.as_ref().map(|u| u.as_str()).unwrap_or("");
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
        let local_scores = Self::local_analysis(repo_name, url).await?;

        // Combine scores
        let overall_score = 0.7 * api_score + 0.3 * local_scores.overall_local;

        let result = RepositoryResult {
            name: repo.name.clone(),
            full_name: repo_name.to_string(),
            url: repo.html_url.as_ref().map(|u| u.as_str()).unwrap_or("").to_string(),
            clone_url: url.to_string(),
            description: repo.description,
            stars,
            forks: repo.forks_count.unwrap_or(0) as u32,
            watchers: repo.watchers_count.unwrap_or(0) as u32,
            language: repo.language.as_ref().and_then(|v| v.as_str()).map(|s| s.to_string()),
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
            local_metrics: local_scores.metrics,
            errors: vec![],
        };

        Ok(result)
    }

    /// Computes activity metrics from commit history
    async fn compute_activity(commits: &[RepoCommit]) -> Option<ActivityMetrics> {
        if commits.is_empty() {
            return None;
        }

        let last_commit = &commits[0];

        Some(ActivityMetrics {
            commits_last_month: commits.len() as u32,
            commits_last_6_months: commits.len() as u32,
            commits_last_year: commits.len() as u32,
            last_commit: last_commit.sha.clone(),
            last_commit_date: last_commit.commit.author.as_ref().and_then(|a| a.date).unwrap_or_else(|| Utc::now()),
            contributors_count: 1, // Simplified
            active_contributors_last_3_months: 1,
            pull_requests_merged_last_month: 0,
            issues_closed_last_month: 0,
            release_frequency: "unknown".to_string(),
            latest_release: None,
        })
    }

    /// Computes API-based quality metrics from repository metadata
    fn compute_api_metrics(
        repo: &Repository,
        activity: &Option<ActivityMetrics>,
    ) -> (f32, ()) {
        let mut score: f32 = 0.0;
        
        // Stars contribute to score
        let stars = repo.stargazers_count.unwrap_or(0);
        if stars > 1000 {
            score += 0.3;
        } else if stars > 100 {
            score += 0.2;
        } else if stars > 10 {
            score += 0.1;
        }
        
        // Forks contribute to score
        let forks = repo.forks_count.unwrap_or(0);
        if forks > 100 {
            score += 0.2;
        } else if forks > 10 {
            score += 0.1;
        }
        
        // Recent activity contributes to score
        if let Some(act) = activity {
            if act.commits_last_month > 0 {
                score += 0.2;
            }
        }
        
        // License presence
        if repo.license.is_some() {
            score += 0.1;
        }
        
        // Description presence
        if repo.description.is_some() {
            score += 0.1;
        }
        
        // Topics presence
        if let Some(topics) = &repo.topics {
            if !topics.is_empty() {
                score += 0.1;
            }
        }
        
        (score.min(1.0), ())
    }

    /// Performs local repository analysis by cloning and scanning
    async fn local_analysis(
        repo_name: &str,
        url: &str,
    ) -> SearchResult<LocalScores> {
        // Create temp directory for cloning
        let temp_dir = TempDir::new()
            .map_err(|e| SearchError::LocalAnalysisError(format!("Temp dir: {}", e)))?;
        
        let repo_path = temp_dir.path();
        
        // Clone repository using gix
        let gix_repo = match gix::prepare_clone(url, repo_path) {
            Ok(mut prep) => {
                match prep.fetch_then_checkout(gix::progress::Discard, &AtomicBool::new(false)) {
                    Ok((checkout, _)) => Some(checkout.persist()),
                    Err(e) => {
                        warn!("Clone failed for {}: {}", repo_name, e);
                        return Ok(LocalScores {
                            overall_local: 0.3,
                            readme_score: 0.0,
                            coverage_score: 0.0,
                            metrics: None,
                        });
                    }
                }
            },
            Err(e) => {
                warn!("Clone prep failed for {}: {}", repo_name, e);
                return Ok(LocalScores {
                    overall_local: 0.3,
                    readme_score: 0.0,
                    coverage_score: 0.0,
                    metrics: None,
                });
            }
        };

        // Calculate signed commits ratio synchronously to avoid Send issues
        let signed_commits_ratio = if let Some(repo) = gix_repo.as_ref() {
            let mut total_commits = 0u32;
            let mut signed_commits = 0u32;

            if let Ok(head) = repo.head() {
                if let Some(mut head_ref) = head.try_into_referent() {
                    if let Ok(peeled) = head_ref.peel_to_id_in_place() {
                        let walk = peeled
                            .ancestors()
                            .sorting(gix::revision::walk::Sorting::ByCommitTime(Default::default()))
                            .all();

                        if let Ok(iter) = walk {
                            for commit_result in iter.take(100) {
                                if let Ok(commit_info) = commit_result {
                                    if let Ok(commit_obj) = repo.find_object(commit_info.id) {
                                        if let Ok(commit) = commit_obj.try_into_commit() {
                                            total_commits += 1;
                                            if commit.signature().is_ok() {
                                                signed_commits += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if total_commits > 0 {
                signed_commits as f32 / total_commits as f32
            } else {
                0.0
            }
        } else {
            0.0
        };

        // Collect metrics with timeout protection (pass ratio instead of repo reference)
        let local_metrics = match tokio::time::timeout(
            Duration::from_secs(10),
            Self::collect_local_metrics(repo_path, signed_commits_ratio)
        ).await {
            Ok(Some(metrics)) => metrics,
            Ok(None) => {
                warn!("Metrics collection failed for {}", repo_name);
                return Ok(LocalScores {
                    overall_local: 0.3,
                    readme_score: 0.0,
                    coverage_score: 0.0,
                    metrics: None,
                });
            },
            Err(_) => {
                warn!("Timeout collecting metrics for {}", repo_name);
                return Ok(LocalScores {
                    overall_local: 0.3,
                    readme_score: 0.0,
                    coverage_score: 0.0,
                    metrics: None,
                });
            }
        };
        
        // Calculate scores from metrics
        let readme_score = local_metrics.readme_quality.quality_score / 100.0;
        let coverage_score = local_metrics.test_metrics.test_coverage_estimate;
        let overall_local = (readme_score + coverage_score) / 2.0;
        
        Ok(LocalScores {
            overall_local,
            readme_score,
            coverage_score,
            metrics: Some(local_metrics),
        })
    }

    /// Orchestrates collection of all local metrics
    async fn collect_local_metrics(
        repo_path: &Path, 
        signed_commits_ratio: f32,
    ) -> Option<LocalMetrics> {
        let readme_quality = Self::collect_readme_metrics(repo_path).await?;
        let code_quality = Self::collect_code_quality_metrics(repo_path).await?;
        let test_metrics = Self::collect_test_metrics(repo_path, code_quality.code_lines).await?;
        let ci_cd_metrics = Self::collect_ci_cd_metrics(repo_path).await?;
        let documentation_metrics = Self::collect_documentation_metrics(repo_path).await?;
        let dependency_metrics = Self::collect_dependency_metrics(repo_path).await?;
        let security_metrics = Self::collect_security_metrics(repo_path, signed_commits_ratio).await?;
        let structure_metrics = Self::collect_structure_metrics(repo_path).await?;
        
        Some(LocalMetrics {
            readme_quality,
            code_quality,
            test_metrics,
            ci_cd_metrics,
            documentation_metrics,
            security_metrics,
            dependency_metrics,
            structure_metrics,
        })
    }

    /// Collects README quality metrics
    async fn collect_readme_metrics(repo_path: &Path) -> Option<ReadmeMetrics> {
        lazy_static! {
            static ref HEADER_RE: Regex = Regex::new(r"(?m)^#{1,6}\s+(.+)$")
                .expect("BUG: Hardcoded HEADER_RE regex pattern should always compile");
            static ref CODE_BLOCK_RE: Regex = Regex::new(r"```[\s\S]*?```")
                .expect("BUG: Hardcoded CODE_BLOCK_RE regex pattern should always compile");
            static ref LINK_RE: Regex = Regex::new(r"\[([^\]]+)\]\(([^)]+)\)")
                .expect("BUG: Hardcoded LINK_RE regex pattern should always compile");
            static ref IMAGE_RE: Regex = Regex::new(r"!\[([^\]]*)\]\(([^)]+)\)")
                .expect("BUG: Hardcoded IMAGE_RE regex pattern should always compile");
            static ref BADGE_RE: Regex = Regex::new(r"!\[([^\]]*)\]\(https://img\.shields\.io/[^)]+\)")
                .expect("BUG: Hardcoded BADGE_RE regex pattern should always compile");
        }
        
        // Find README file (case-insensitive)
        let readme_variants = ["README.md", "README.txt", "README.rst", "README", "Readme.md", "readme.md"];
        
        let mut readme_path = None;
        for variant in &readme_variants {
            let path = repo_path.join(variant);
            if path.exists() {
                readme_path = Some(path);
                break;
            }
        }
        
        let readme_path = readme_path?;
        let content = std::fs::read_to_string(&readme_path).ok()?;
        
        let length = content.len() as u32;
        let sections_count = HEADER_RE.find_iter(&content).count() as u32;
        let code_blocks_count = CODE_BLOCK_RE.find_iter(&content).count() as u32;
        let links_count = LINK_RE.find_iter(&content).count() as u32;
        let images_count = IMAGE_RE.find_iter(&content).count() as u32;
        let badges_count = BADGE_RE.find_iter(&content).count() as u32;
        
        let content_lower = content.to_lowercase();
        let table_of_contents = content_lower.contains("table of contents") || content_lower.contains("## contents");
        let installation_instructions = content_lower.contains("install") || content_lower.contains("setup");
        let usage_examples = content_lower.contains("usage") || content_lower.contains("example") || code_blocks_count > 0;
        let api_documentation = content_lower.contains("api") || content_lower.contains("reference");
        let license_mentioned = content_lower.contains("license") || content_lower.contains("mit") || content_lower.contains("apache");
        let contributing_guidelines = content_lower.contains("contribut");
        
        // Calculate quality score
        let mut quality_score: f32 = 0.0;
        if length > 1000 { quality_score += 20.0; } else if length > 500 { quality_score += 10.0; }
        if sections_count >= 5 { quality_score += 20.0; } else if sections_count >= 3 { quality_score += 10.0; }
        if code_blocks_count > 0 { quality_score += 15.0; }
        if links_count > 3 { quality_score += 10.0; }
        if images_count > 0 { quality_score += 5.0; }
        if badges_count > 0 { quality_score += 5.0; }
        if table_of_contents { quality_score += 5.0; }
        if installation_instructions { quality_score += 10.0; }
        if usage_examples { quality_score += 10.0; }
        if api_documentation { quality_score += 5.0; }
        if license_mentioned { quality_score += 5.0; }
        if contributing_guidelines { quality_score += 5.0; }
        
        Some(ReadmeMetrics {
            exists: true,
            length,
            sections_count,
            code_blocks_count,
            links_count,
            images_count,
            badges_count,
            table_of_contents,
            installation_instructions,
            usage_examples,
            api_documentation,
            license_mentioned,
            contributing_guidelines,
            quality_score: quality_score.min(100.0),
        })
    }

    /// Collects code quality metrics
    async fn collect_code_quality_metrics(repo_path: &Path) -> Option<CodeQualityMetrics> {
        let mut total_lines = 0u32;
        let mut code_lines = 0u32;
        let mut comment_lines = 0u32;
        let mut blank_lines = 0u32;
        let mut files_count = 0u32;
        let mut languages: HashMap<String, u32> = HashMap::new();
        let mut total_function_lines = 0u32;
        let mut function_count = 0u32;
        let mut total_complexity = 0u32;
        let mut line_hashes: HashMap<u64, u32> = HashMap::new();
        let mut duplicate_lines = 0u32;
        
        for entry in WalkDir::new(repo_path)
            .into_iter()
            .filter_entry(|e| !is_hidden(e) && !is_git_dir(e) && !is_vendor_dir(e))
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            
            // Detect language by extension
            let lang = match ext {
                "rs" => "Rust",
                "py" => "Python",
                "js" | "jsx" => "JavaScript",
                "ts" | "tsx" => "TypeScript",
                "go" => "Go",
                "java" => "Java",
                "c" | "h" => "C",
                "cpp" | "cc" | "cxx" | "hpp" => "C++",
                "rb" => "Ruby",
                "php" => "PHP",
                "swift" => "Swift",
                "kt" | "kts" => "Kotlin",
                "cs" => "C#",
                "sh" | "bash" => "Shell",
                _ => continue,
            };
            
            files_count += 1;
            *languages.entry(lang.to_string()).or_insert(0) += 1;
            
            if let Ok(content) = std::fs::read_to_string(path) {
                let is_comment = |line: &str, extension: &str| -> bool {
                    match extension {
                        "rs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "java" | "js" | "jsx" |
                        "ts" | "tsx" | "go" | "swift" | "kt" | "kts" | "cs" | "php" => {
                            line.starts_with("//") || line.starts_with("/*") || line.starts_with("*")
                        }
                        "py" | "sh" | "bash" | "rb" => {
                            line.starts_with("#")
                        }
                        _ => false
                    }
                };

                let is_function_start = |line: &str, extension: &str| -> bool {
                    match extension {
                        "rs" => line.contains("fn ") && line.contains("{"),
                        "py" => line.starts_with("def ") && line.contains(":"),
                        "js" | "jsx" | "ts" | "tsx" => {
                            (line.contains("function ") || line.contains("=>")) &&
                            (line.contains("{") || line.contains("("))
                        }
                        "go" => line.starts_with("func ") && line.contains("{"),
                        "java" | "cs" | "kt" | "kts" => {
                            (line.contains("public ") || line.contains("private ") ||
                             line.contains("protected ")) && line.contains("(") && line.contains("{")
                        }
                        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" => {
                            line.contains("(") && line.contains(")") && line.contains("{") &&
                            !line.starts_with("if") && !line.starts_with("while") && !line.starts_with("for")
                        }
                        "rb" => line.starts_with("def "),
                        "php" => line.contains("function ") && line.contains("{"),
                        "swift" => line.contains("func ") && line.contains("{"),
                        _ => false
                    }
                };

                let mut in_function = false;
                let mut brace_depth = 0;
                let mut current_function_lines = 0u32;

                for line in content.lines() {
                    total_lines += 1;
                    let trimmed = line.trim();

                    if trimmed.is_empty() {
                        blank_lines += 1;
                    } else if is_comment(trimmed, ext) {
                        comment_lines += 1;
                    } else {
                        code_lines += 1;

                        // Count decision points for cyclomatic complexity
                        total_complexity += trimmed.matches("if ").count() as u32;
                        total_complexity += trimmed.matches("else if").count() as u32;
                        total_complexity += trimmed.matches("for ").count() as u32;
                        total_complexity += trimmed.matches("while ").count() as u32;
                        total_complexity += trimmed.matches("case ").count() as u32;
                        total_complexity += trimmed.matches("catch ").count() as u32;
                        total_complexity += trimmed.matches("&&").count() as u32;
                        total_complexity += trimmed.matches("||").count() as u32;
                        total_complexity += trimmed.matches('?').count() as u32;

                        // Track duplicate lines (ignore very short lines)
                        if trimmed.len() > 10 {
                            let mut hasher = std::collections::hash_map::DefaultHasher::new();
                            trimmed.hash(&mut hasher);
                            let hash = hasher.finish();

                            let count = line_hashes.entry(hash).or_insert(0);
                            *count += 1;
                            if *count > 1 {
                                duplicate_lines += 1;
                            }
                        }
                    }

                    // Track function boundaries
                    if !in_function && is_function_start(trimmed, ext) {
                        in_function = true;
                        current_function_lines = 1;
                        brace_depth = trimmed.matches('{').count() as i32 - trimmed.matches('}').count() as i32;
                    } else if in_function {
                        current_function_lines += 1;
                        brace_depth += trimmed.matches('{').count() as i32;
                        brace_depth -= trimmed.matches('}').count() as i32;

                        if brace_depth <= 0 || (ext == "py" && !trimmed.is_empty() && !trimmed.starts_with(' ') && !trimmed.starts_with('\t')) {
                            function_count += 1;
                            total_function_lines += current_function_lines;
                            in_function = false;
                            brace_depth = 0;
                            current_function_lines = 0;
                        }
                    }
                }
            }
        }
        
        let comment_ratio = if total_lines > 0 {
            comment_lines as f32 / total_lines as f32
        } else {
            0.0
        };

        let average_function_length = if function_count > 0 {
            total_function_lines as f32 / function_count as f32
        } else {
            0.0
        };

        let cyclomatic_complexity = if function_count > 0 {
            total_complexity as f32 / function_count as f32
        } else {
            0.0
        };

        let duplicate_code_ratio = if code_lines > 0 {
            duplicate_lines as f32 / code_lines as f32
        } else {
            0.0
        };

        Some(CodeQualityMetrics {
            total_lines,
            code_lines,
            comment_lines,
            blank_lines,
            comment_ratio,
            average_function_length,
            cyclomatic_complexity,
            duplicate_code_ratio,
            files_count,
            languages,
        })
    }

    /// Collects test metrics
    async fn collect_test_metrics(repo_path: &Path, code_lines: u32) -> Option<TestMetrics> {
        let mut test_files_count = 0u32;
        let mut test_lines = 0u32;
        let mut test_frameworks = Vec::new();
        let mut has_unit_tests = false;
        let mut has_integration_tests = false;
        let mut has_e2e_tests = false;
        let mut has_benchmark_tests = false;
        let mut assertion_count = 0u32;
        
        // Check for test directories
        let test_dirs = ["test", "tests", "__tests__", "spec", "e2e"];
        let mut has_test_dir = false;
        for dir in &test_dirs {
            if repo_path.join(dir).exists() {
                has_test_dir = true;
                if *dir == "e2e" {
                    has_e2e_tests = true;
                }
                break;
            }
        }
        
        // Scan for test files
        for entry in WalkDir::new(repo_path)
            .into_iter()
            .filter_entry(|e| !is_hidden(e) && !is_git_dir(e) && !is_vendor_dir(e))
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            
            let path = entry.path();
            let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            
            // Check if it's a test file
            let is_test_file = file_name.contains("_test.") || 
                               file_name.contains("_spec.") || 
                               file_name.starts_with("test_") ||
                               file_name.contains(".test.") ||
                               file_name.contains(".spec.") ||
                               path.components().any(|c| {
                                   let s = c.as_os_str().to_str().unwrap_or("");
                                   test_dirs.contains(&s)
                               });
            
            if is_test_file {
                test_files_count += 1;
                
                if let Ok(content) = std::fs::read_to_string(path) {
                    test_lines += content.lines().count() as u32;

                    // Count assertions
                    assertion_count += content.matches("assert").count() as u32;
                    assertion_count += content.matches("expect").count() as u32;
                    assertion_count += content.matches("should").count() as u32;
                    assertion_count += content.matches("assertEqual").count() as u32;
                    assertion_count += content.matches("assertTrue").count() as u32;

                    // Detect frameworks
                    if content.contains("pytest") || content.contains("unittest") {
                        if !test_frameworks.contains(&"pytest".to_string()) {
                            test_frameworks.push("pytest".to_string());
                        }
                    }
                    if content.contains("jest") || content.contains("describe(") {
                        if !test_frameworks.contains(&"jest".to_string()) {
                            test_frameworks.push("jest".to_string());
                        }
                    }
                    if content.contains("#[test]") || content.contains("#[cfg(test)]") {
                        if !test_frameworks.contains(&"cargo test".to_string()) {
                            test_frameworks.push("cargo test".to_string());
                        }
                    }
                    if content.contains("@Test") {
                        if !test_frameworks.contains(&"JUnit".to_string()) {
                            test_frameworks.push("JUnit".to_string());
                        }
                    }
                    
                    // Detect test types
                    if file_name.contains("unit") {
                        has_unit_tests = true;
                    }
                    if file_name.contains("integration") || file_name.contains("integ") {
                        has_integration_tests = true;
                    }
                    if file_name.contains("e2e") || file_name.contains("end-to-end") {
                        has_e2e_tests = true;
                    }
                    if file_name.contains("bench") {
                        has_benchmark_tests = true;
                    }
                }
            }
        }
        
        let has_tests = test_files_count > 0 || has_test_dir;
        let test_to_code_ratio = if code_lines > 0 {
            test_lines as f32 / code_lines as f32
        } else {
            0.0
        };
        
        let test_coverage_estimate = if has_tests {
            // Base estimate from file count
            let mut estimate: f32 = if test_files_count > 10 {
                0.7
            } else if test_files_count > 5 {
                0.5
            } else {
                0.3
            };

            // Adjust based on test-to-code ratio
            if test_to_code_ratio > 0.5 {
                estimate += 0.1;
            } else if test_to_code_ratio < 0.1 {
                estimate -= 0.1;
            }

            // Adjust based on assertion density
            let assertions_per_100_lines = if test_lines > 0 {
                (assertion_count as f32 / test_lines as f32) * 100.0
            } else {
                0.0
            };

            if assertions_per_100_lines > 5.0 {
                estimate += 0.1;
            } else if assertions_per_100_lines < 1.0 {
                estimate -= 0.1;
            }

            estimate.clamp(0.0, 1.0)
        } else {
            0.0
        };
        
        Some(TestMetrics {
            has_tests,
            test_files_count,
            test_lines,
            test_coverage_estimate,
            test_frameworks,
            integration_tests: has_integration_tests,
            unit_tests: has_unit_tests || has_tests,
            e2e_tests: has_e2e_tests,
            benchmark_tests: has_benchmark_tests,
            test_to_code_ratio,
        })
    }

    /// Collects CI/CD metrics
    async fn collect_ci_cd_metrics(repo_path: &Path) -> Option<CiCdMetrics> {
        let mut ci_providers = Vec::new();
        let mut workflow_files = 0u32;
        let mut has_ci = false;
        let mut test_automation = false;
        let mut deployment_automation = false;
        let mut code_quality_checks = false;
        let mut security_scanning = false;
        let mut dependency_updates = false;
        let mut release_automation = false;
        
        // Check for GitHub Actions
        let gh_actions = repo_path.join(".github/workflows");
        if gh_actions.exists() {
            has_ci = true;
            ci_providers.push("GitHub Actions".to_string());
            if let Ok(entries) = std::fs::read_dir(&gh_actions) {
                workflow_files = entries.count() as u32;
            }
            
            // Scan workflow files
            for entry in WalkDir::new(&gh_actions).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if content.contains("test") || content.contains("cargo test") || content.contains("npm test") {
                            test_automation = true;
                        }
                        if content.contains("deploy") {
                            deployment_automation = true;
                        }
                        if content.contains("lint") || content.contains("clippy") {
                            code_quality_checks = true;
                        }
                        if content.contains("security") || content.contains("audit") {
                            security_scanning = true;
                        }
                        if content.contains("dependabot") || content.contains("renovate") {
                            dependency_updates = true;
                        }
                        if content.contains("release") {
                            release_automation = true;
                        }
                    }
                }
            }
        }
        
        // Check for other CI systems
        if repo_path.join(".travis.yml").exists() {
            has_ci = true;
            ci_providers.push("Travis CI".to_string());
        }
        if repo_path.join(".circleci").exists() {
            has_ci = true;
            ci_providers.push("CircleCI".to_string());
        }
        if repo_path.join("Jenkinsfile").exists() {
            has_ci = true;
            ci_providers.push("Jenkins".to_string());
        }
        if repo_path.join(".gitlab-ci.yml").exists() {
            has_ci = true;
            ci_providers.push("GitLab CI".to_string());
        }
        
        Some(CiCdMetrics {
            has_ci,
            ci_providers,
            workflow_files,
            build_status: "unknown".to_string(),
            test_automation,
            deployment_automation,
            code_quality_checks,
            security_scanning,
            dependency_updates,
            release_automation,
        })
    }

    /// Collects documentation metrics
    async fn collect_documentation_metrics(repo_path: &Path) -> Option<DocumentationMetrics> {
        let docs_dir = repo_path.join("docs");
        let has_docs_folder = docs_dir.exists();
        
        let mut docs_files_count = 0u32;
        if has_docs_folder {
            for entry in WalkDir::new(&docs_dir).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    let path = entry.path();
                    if let Some(ext) = path.extension() {
                        if ["md", "rst", "txt", "adoc"].contains(&ext.to_str().unwrap_or("")) {
                            docs_files_count += 1;
                        }
                    }
                }
            }
        }
        
        let api_docs_generated = repo_path.join("target/doc").exists() ||
                                 repo_path.join("docs/api").exists() ||
                                 repo_path.join("build/docs").exists();
        
        let changelog_exists = repo_path.join("CHANGELOG.md").exists() ||
                               repo_path.join("CHANGELOG").exists() ||
                               repo_path.join("HISTORY.md").exists();
        
        let contributing_guide = repo_path.join("CONTRIBUTING.md").exists() ||
                                 repo_path.join("CONTRIBUTING").exists();
        
        let code_of_conduct = repo_path.join("CODE_OF_CONDUCT.md").exists();
        
        let issue_templates = repo_path.join(".github/ISSUE_TEMPLATE").exists();
        let pr_templates = repo_path.join(".github/PULL_REQUEST_TEMPLATE.md").exists() ||
                           repo_path.join(".github/pull_request_template.md").exists();
        
        Some(DocumentationMetrics {
            has_docs_folder,
            docs_files_count,
            api_docs_generated,
            changelog_exists,
            contributing_guide,
            code_of_conduct,
            issue_templates,
            pr_templates,
            wiki_pages: 0, // Cannot detect from local clone
        })
    }

    /// Collects security metrics
    async fn collect_security_metrics(
        repo_path: &Path, 
        signed_commits_ratio: f32,
    ) -> Option<SecurityMetrics> {
        let security_policy = repo_path.join("SECURITY.md").exists();
        let vulnerability_disclosure = security_policy || repo_path.join(".github/SECURITY.md").exists();

        let dependency_scanning = repo_path.join(".github/dependabot.yml").exists() ||
                                  repo_path.join(".github/renovate.json").exists();

        // Scan for common secret patterns in code files
        let secrets_scanning = Self::detect_secrets(repo_path);

        // Detect CVE references in documentation and security files
        let cve_references = Self::count_cve_references(repo_path);

        Some(SecurityMetrics {
            security_policy,
            vulnerability_disclosure,
            dependency_scanning,
            secrets_scanning,
            signed_commits_ratio,
            security_advisories: 0,
            cve_references,
            license_compatibility: repo_path.join("LICENSE").exists() || repo_path.join("LICENSE.md").exists(),
        })
    }

    /// Collects dependency metrics
    async fn collect_dependency_metrics(repo_path: &Path) -> Option<DependencyMetrics> {
        let mut direct_dependencies = 0u32;
        let mut dev_dependencies = 0u32;
        let mut package_managers = Vec::new();
        let mut lock_files_present = false;
        
        // Rust - Cargo.toml
        if let Ok(content) = std::fs::read_to_string(repo_path.join("Cargo.toml")) {
            package_managers.push("Cargo".to_string());
            if let Ok(toml_value) = content.parse::<TomlValue>() {
                if let Some(deps) = toml_value.get("dependencies").and_then(|v| v.as_table()) {
                    direct_dependencies += deps.len() as u32;
                }
                if let Some(dev_deps) = toml_value.get("dev-dependencies").and_then(|v| v.as_table()) {
                    dev_dependencies += dev_deps.len() as u32;
                }
            }
            if repo_path.join("Cargo.lock").exists() {
                lock_files_present = true;
            }
        }
        
        // JavaScript/Node - package.json
        if let Ok(content) = std::fs::read_to_string(repo_path.join("package.json")) {
            package_managers.push("npm".to_string());
            if let Ok(json_value) = serde_json::from_str::<JsonValue>(&content) {
                if let Some(deps) = json_value.get("dependencies").and_then(|v| v.as_object()) {
                    direct_dependencies += deps.len() as u32;
                }
                if let Some(dev_deps) = json_value.get("devDependencies").and_then(|v| v.as_object()) {
                    dev_dependencies += dev_deps.len() as u32;
                }
            }
            if repo_path.join("package-lock.json").exists() || repo_path.join("yarn.lock").exists() {
                lock_files_present = true;
            }
        }
        
        // Python - requirements.txt or pyproject.toml
        if repo_path.join("requirements.txt").exists() {
            package_managers.push("pip".to_string());
            if let Ok(content) = std::fs::read_to_string(repo_path.join("requirements.txt")) {
                direct_dependencies += content.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count() as u32;
            }
        }
        if repo_path.join("Pipfile").exists() || repo_path.join("poetry.lock").exists() {
            lock_files_present = true;
        }
        
        // Go - go.mod
        if repo_path.join("go.mod").exists() {
            package_managers.push("Go modules".to_string());
            if let Ok(content) = std::fs::read_to_string(repo_path.join("go.mod")) {
                let mut in_require_block = false;
                for line in content.lines() {
                    let trimmed = line.trim();

                    // Check for start of require block
                    if trimmed.starts_with("require (") || trimmed == "require (" {
                        in_require_block = true;
                        continue;
                    }

                    // Check for end of require block
                    if in_require_block && trimmed.starts_with(')') {
                        in_require_block = false;
                        continue;
                    }

                    // Count dependencies inside require block
                    if in_require_block && !trimmed.is_empty() && !trimmed.starts_with("//") {
                        direct_dependencies += 1;
                    }

                    // Handle single-line require statements
                    if !in_require_block && trimmed.starts_with("require ") && !trimmed.contains('(') {
                        direct_dependencies += 1;
                    }
                }
            }
            if repo_path.join("go.sum").exists() {
                lock_files_present = true;
            }
        }
        
        let total_dependencies = direct_dependencies + dev_dependencies;
        
        // Calculate freshness score based on dependency management practices
        let dependency_freshness_score = if lock_files_present {
            // Lock files present = dependencies are pinned and managed
            0.7
        } else if !package_managers.is_empty() {
            // Has package manager but no lock file = less fresh
            0.4
        } else {
            // No dependency management detected
            0.0
        };
        
        // Note: Querying vulnerable dependencies would require GitHub API access (Dependabot)
        // Since we're in local analysis context, we default to 0
        let vulnerable_dependencies = 0u32;
        
        Some(DependencyMetrics {
            total_dependencies,
            direct_dependencies,
            dev_dependencies,
            // Detecting outdated dependencies requires external APIs (npm registry, crates.io, PyPI, etc.)
            // to compare current versions against latest available. This would add significant latency
            // and external dependencies. Returns 0 to indicate this metric is not calculated locally.
            outdated_dependencies: 0,
            vulnerable_dependencies,
            dependency_freshness_score,
            package_managers,
            lock_files_present,
        })
    }

    /// Counts CVE references in documentation and security files
    fn count_cve_references(repo_path: &Path) -> u32 {
        lazy_static! {
            static ref CVE_RE: Regex = Regex::new(r"CVE-\d{4}-\d{4,}")
                .expect("BUG: Hardcoded CVE_RE regex pattern should always compile");
        }

        let mut cve_count = 0u32;
        let check_files = [
            "SECURITY.md",
            "CHANGELOG.md",
            "HISTORY.md",
            "README.md",
            ".github/SECURITY.md"
        ];

        for file_name in &check_files {
            let file_path = repo_path.join(file_name);
            if let Ok(content) = std::fs::read_to_string(&file_path) {
                cve_count += CVE_RE.find_iter(&content).count() as u32;
            }
        }

        // Also check docs directory
        let docs_dir = repo_path.join("docs");
        if docs_dir.exists() {
            for entry in WalkDir::new(&docs_dir)
                .max_depth(2)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().is_file() {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        cve_count += CVE_RE.find_iter(&content).count() as u32;
                    }
                }
            }
        }

        cve_count
    }

    /// Detects potential secrets in code files
    fn detect_secrets(repo_path: &Path) -> bool {
        lazy_static! {
            static ref API_KEY_RE: Regex = Regex::new(r#"(?i)(api[_-]?key|apikey)\s*[:=]\s*['"][a-zA-Z0-9_-]{20,}['"]"#)
                .expect("BUG: Hardcoded API_KEY_RE regex pattern should always compile");
            static ref AWS_KEY_RE: Regex = Regex::new(r"(?i)(aws_access_key_id|aws_secret_access_key)\s*[:=]")
                .expect("BUG: Hardcoded AWS_KEY_RE regex pattern should always compile");
            static ref PRIVATE_KEY_RE: Regex = Regex::new(r"-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----")
                .expect("BUG: Hardcoded PRIVATE_KEY_RE regex pattern should always compile");
            static ref PASSWORD_RE: Regex = Regex::new(r#"(?i)(password|passwd|pwd)\s*[:=]\s*['"][^'"]{8,}['"]"#)
                .expect("BUG: Hardcoded PASSWORD_RE regex pattern should always compile");
            static ref TOKEN_RE: Regex = Regex::new(r#"(?i)(token|secret|auth)\s*[:=]\s*['"][a-zA-Z0-9_-]{20,}['"]"#)
                .expect("BUG: Hardcoded TOKEN_RE regex pattern should always compile");
        }

        for entry in WalkDir::new(repo_path)
            .max_depth(3)
            .into_iter()
            .filter_entry(|e| !is_hidden(e) && !is_git_dir(e) && !is_vendor_dir(e))
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();
            if let Ok(content) = std::fs::read_to_string(path) {
                if API_KEY_RE.is_match(&content) ||
                   AWS_KEY_RE.is_match(&content) ||
                   PRIVATE_KEY_RE.is_match(&content) ||
                   PASSWORD_RE.is_match(&content) ||
                   TOKEN_RE.is_match(&content) {
                    return true;
                }
            }
        }

        false
    }

    /// Collects structure metrics
    async fn collect_structure_metrics(repo_path: &Path) -> Option<StructureMetrics> {
        let mut root_files = Vec::new();
        
        if let Ok(entries) = std::fs::read_dir(repo_path) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    if let Some(name) = entry.file_name().to_str() {
                        root_files.push(name.to_string());
                    }
                }
            }
        }
        
        let has_src = repo_path.join("src").exists();
        let has_lib = repo_path.join("lib").exists();
        let has_tests = repo_path.join("tests").exists() || repo_path.join("test").exists();
        let has_docs = repo_path.join("docs").exists();
        let has_examples = repo_path.join("examples").exists();
        let has_bin = repo_path.join("bin").exists();
        
        let follows_conventions = has_src || has_lib;
        let modular_structure = (has_src || has_lib) && has_tests;
        let separation_of_concerns = has_src && has_tests && has_docs;
        let configuration_externalized = root_files.iter().any(|f| {
            f.ends_with(".toml") || f.ends_with(".yaml") || f.ends_with(".yml") || 
            f.ends_with(".json") || f == ".env.example"
        });
        
        let directory_structure_score = calculate_structure_score(
            has_src, has_lib, has_tests, has_docs, has_examples, has_bin
        );
        
        Some(StructureMetrics {
            root_files,
            directory_structure_score,
            follows_conventions,
            modular_structure,
            separation_of_concerns,
            configuration_externalized,
        })
    }
}

/// Helper function to check if entry is hidden
fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.file_name()
        .to_str()
        .map(|s| s.starts_with('.'))
        .unwrap_or(false)
}

/// Helper function to check if entry is .git directory
fn is_git_dir(entry: &walkdir::DirEntry) -> bool {
    entry.file_name().to_str() == Some(".git")
}

/// Helper function to check if entry is vendor/node_modules
fn is_vendor_dir(entry: &walkdir::DirEntry) -> bool {
    let name = entry.file_name().to_str().unwrap_or("");
    name == "node_modules" || name == "vendor" || name == "target"
}

/// Calculate structure quality score
fn calculate_structure_score(
    has_src: bool,
    has_lib: bool,
    has_tests: bool,
    has_docs: bool,
    has_examples: bool,
    has_bin: bool,
) -> f32 {
    let mut score: f32 = 0.0;
    
    if has_src || has_lib {
        score += 0.3;
    }
    if has_tests {
        score += 0.25;
    }
    if has_docs {
        score += 0.2;
    }
    if has_examples {
        score += 0.1;
    }
    if has_bin {
        score += 0.05;
    }
    if (has_src || has_lib) && has_tests {
        score += 0.1;
    }
    
    score.min(1.0)
}

// ============================================================================
// SearchProvider trait implementation
// ============================================================================

impl SearchProvider for GithubSearch {
    /// Executes a repository search with the instance's default configuration.
    ///
    /// This method:
    /// 1. Uses the pre-configured cache, rate limiter, and concurrency controls
    /// 2. Spawns an async task to perform the search
    /// 3. Returns a SearchSession stream that will yield the complete result
    ///
    /// # Example
    ///
    /// ```no_run
    /// use gitgix::github::{GithubSearch, SearchProvider, SearchQuery};
    /// use futures::StreamExt;
    ///
    /// #[tokio::main]
    /// async fn main() {
    ///     let search = GithubSearch::new("github_token".to_string()).unwrap();
    ///     let query = SearchQuery {
    ///         terms: vec!["rust".to_string(), "async".to_string()],
    ///         language: Some("Rust".to_string()),
    ///         min_stars: 100,
    ///         license: None,
    ///         created_after: None,
    ///         pushed_after: None,
    ///         topic: None,
    ///         user: None,
    ///         org: None,
    ///         exclude_forks: true,
    ///         exclude_archived: true,
    ///     };
    ///     
    ///     let mut session = search.search(query);
    ///     while let Some(result) = session.next().await {
    ///         match result {
    ///             Ok(output) => {
    ///                 println!("Found {} repositories", output.results.len());
    ///                 for repo in output.results {
    ///                     println!("  - {} ({} stars)", repo.name, repo.stars);
    ///                 }
    ///             }
    ///             Err(e) => eprintln!("Search error: {}", e),
    ///         }
    ///     }
    /// }
    /// ```
    fn search(&self, query: SearchQuery) -> SearchSession {
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        
        // Clone all necessary data for the spawned task
        let octocrab = self.octocrab.clone();
        let cache = self.cache.clone();
        let concurrency = self.concurrency.clone();
        let token = self.token.clone();
        let config = self.config.clone();
        let rate_limiter = self.rate_limiter.clone();

        // Spawn async task to perform the search
        tokio::spawn(async move {
            let result = Self::run_search(
                query,
                octocrab,
                cache,
                concurrency,
                token,
                config,
                rate_limiter,
            ).await;
            
            // Send the result through the channel (ignore send errors if receiver dropped)
            let _ = tx.send(result).await;
        });

        SearchSession::new(rx)
    }

    /// Executes a repository search with a custom configuration.
    ///
    /// This method allows overriding the search behavior with custom settings
    /// while still using the instance's authentication and infrastructure.
    ///
    /// # Arguments
    ///
    /// * `query` - The search query parameters
    /// * `config` - Custom search configuration (cache size, concurrency, timeouts, etc.)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use gitgix::github::{GithubSearch, SearchProvider, SearchQuery, SearchConfig};
    /// use std::time::Duration;
    /// use futures::StreamExt;
    ///
    /// #[tokio::main]
    /// async fn main() {
    ///     let search = GithubSearch::new("github_token".to_string()).unwrap();
    ///     
    ///     let query = SearchQuery {
    ///         terms: vec!["machine-learning".to_string()],
    ///         language: Some("Python".to_string()),
    ///         min_stars: 1000,
    ///         license: None,
    ///         created_after: None,
    ///         pushed_after: None,
    ///         topic: None,
    ///         user: None,
    ///         org: None,
    ///         exclude_forks: true,
    ///         exclude_archived: true,
    ///     };
    ///     
    ///     // Use custom config with higher concurrency and longer timeout
    ///     let config = SearchConfig {
    ///         cache_capacity: 2000,
    ///         concurrency_limit: 20,
    ///         max_file_size: 2_097_152, // 2MB
    ///         max_repo_size: 2_147_483_648, // 2GB
    ///         fetch_timeout: Duration::from_secs(60),
    ///         api_timeout: Duration::from_secs(20),
    ///         rate_limit_buffer: 50,
    ///         cache_ttl: Duration::from_secs(7200), // 2 hours
    ///     };
    ///     
    ///     let mut session = search.search_with_config(query, config);
    ///     while let Some(result) = session.next().await {
    ///         match result {
    ///             Ok(output) => println!("Search completed: {} repos", output.results.len()),
    ///             Err(e) => eprintln!("Error: {}", e),
    ///         }
    ///     }
    /// }
    /// ```
    fn search_with_config(&self, query: SearchQuery, config: SearchConfig) -> SearchSession {
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        
        // Clone all necessary data for the spawned task
        let octocrab = self.octocrab.clone();
        let cache = self.cache.clone();
        let concurrency = self.concurrency.clone();
        let token = self.token.clone();
        let rate_limiter = self.rate_limiter.clone();

        // Spawn async task to perform the search with custom config
        tokio::spawn(async move {
            let result = Self::run_search(
                query,
                octocrab,
                cache,
                concurrency,
                token,
                config, // Use the provided config instead of self.config
                rate_limiter,
            ).await;
            
            // Send the result through the channel (ignore send errors if receiver dropped)
            let _ = tx.send(result).await;
        });

        SearchSession::new(rx)
    }
}
