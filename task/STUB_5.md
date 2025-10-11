# STUB_5: Implement Local Repository Metrics Collection

## OBJECTIVE

Implement local repository metrics collection in [`src/search_repositories.rs`](../src/search_repositories.rs) to populate the `LocalMetrics` structure. Currently, this field is set to `None` at line 805. This feature MUST be fully implemented - all metrics categories are required.

## CRITICAL FINDINGS FROM CODE ANALYSIS

### Current Broken State

**The code does NOT compile** - it calls non-existent functions:

1. **Line 774**: Calls `Self::local_analysis()` which does NOT exist
   ```rust
   let local_scores = Self::local_analysis(repo_name, url, &latest_sha, &token, &config).await?;
   ```

2. **Line 771**: Calls `Self::compute_api_metrics()` which does NOT exist
   ```rust
   let (api_score, _) = Self::compute_api_metrics(&repo, &activity);
   ```

3. **Line 805**: Sets `local_metrics: None` with comment "Simplified for now"

### What Exists vs. What Doesn't

✅ **Already Defined** (Lines 218-344):
- `LocalMetrics` struct with all 8 sub-structures
- `ReadmeMetrics`, `CodeQualityMetrics`, `TestMetrics`, `CiCdMetrics`
- `DocumentationMetrics`, `SecurityMetrics`, `DependencyMetrics`, `StructureMetrics`

❌ **Missing (Must Implement)**:
- `local_analysis()` function
- `compute_api_metrics()` function  
- All 8 metrics collection helper functions
- Actual metrics gathering logic

### Repository Context

The repository analysis happens in `analyze_repo()` function (starting line 734):
- Repository is cloned to a temporary location
- URL and token are available for cloning
- Function must return `RepositoryResult` with populated `local_metrics`

## REQUIRED DEPENDENCIES

Must add to [`Cargo.toml`](../Cargo.toml):

```toml
[dependencies]
# ... existing dependencies ...
serde_yaml = "0.9"     # For parsing CI/CD YAML files
toml = "0.8"           # For parsing Cargo.toml, pyproject.toml, etc.
walkdir = "2.5"        # For recursive directory traversal (may be transitive)
```

**Already Available** (no action needed):
- `serde_json` - Parse package.json, .json files (transitive)
- `regex` - Pattern matching (already imported line 25)
- `std::fs` - File operations (standard library)
- `tokio::fs` - Async file operations (via tokio dependency)

## CODE STRUCTURE AND IMPLEMENTATION LOCATION

### File: `src/search_repositories.rs`

**Where to add new code:**

```rust
// Around line 830+ (after compute_activity function)

impl GithubSearch {
    // ... existing functions ...

    /// Computes API-based quality metrics from repository metadata
    async fn compute_api_metrics(
        repo: &Repository,
        activity: &Option<ActivityMetrics>
    ) -> (f32, ())  {
        // Implementation here
        (0.5, ()) // Placeholder
    }

    /// Performs local repository analysis by cloning and scanning
    async fn local_analysis(
        repo_name: &str,
        url: &str,
        commit_sha: &str,
        token: &str,
        config: &SearchConfig,
    ) -> SearchResult<LocalScores> {
        // Clone repo to temp directory
        // Collect all 8 metrics categories
        // Return LocalScores
        Ok(LocalScores {
            overall_local: 0.5,
            readme_score: 0.5,
            coverage_score: 0.5,
        })
    }

    /// Orchestrates collection of all local metrics
    async fn collect_local_metrics(repo_path: &Path) -> Option<LocalMetrics> {
        // Call all 8 collector functions
        // Return populated LocalMetrics
        None
    }

    // Add 8 metrics collector functions here:
    async fn collect_readme_metrics(repo_path: &Path) -> Option<ReadmeMetrics> { None }
    async fn collect_code_quality_metrics(repo_path: &Path) -> Option<CodeQualityMetrics> { None }
    async fn collect_test_metrics(repo_path: &Path) -> Option<TestMetrics> { None }
    async fn collect_ci_cd_metrics(repo_path: &Path) -> Option<CiCdMetrics> { None }
    async fn collect_documentation_metrics(repo_path: &Path) -> Option<DocumentationMetrics> { None }
    async fn collect_security_metrics(repo_path: &Path) -> Option<SecurityMetrics> { None }
    async fn collect_dependency_metrics(repo_path: &Path) -> Option<DependencyMetrics> { None }
    async fn collect_structure_metrics(repo_path: &Path) -> Option<StructureMetrics> { None }
}

// Helper struct for internal scoring (not part of API)
struct LocalScores {
    overall_local: f32,
    readme_score: f32,
    coverage_score: f32,
}
```

**Update at line 805:**

```rust
// BEFORE:
local_metrics: None, // Simplified for now

// AFTER:
local_metrics: collect_local_metrics(&repo_path).await,
```

## IMPLEMENTATION PATTERNS AND CODE EXAMPLES

### Pattern 1: Repository Cloning

The repository needs to be cloned before analysis. Use gix (already imported):

```rust
use gix::Repository as GixRepository;
use tempfile::TempDir;

async fn local_analysis(
    repo_name: &str,
    url: &str,
    commit_sha: &str,
    token: &str,
    config: &SearchConfig,
) -> SearchResult<LocalScores> {
    // Create temp directory for cloning
    let temp_dir = TempDir::new()
        .map_err(|e| SearchError::LocalAnalysisError(format!("Temp dir: {}", e)))?;
    
    let repo_path = temp_dir.path();
    
    // Clone repository using gix
    let repo = match gix::prepare_clone(url, repo_path) {
        Ok(mut prep) => {
            prep.fetch_then_checkout(gix::progress::Discard, &AtomicBool::new(false))
                .map_err(|e| SearchError::LocalAnalysisError(format!("Clone failed: {}", e)))?
                .0
        },
        Err(e) => return Err(SearchError::LocalAnalysisError(format!("Clone prep failed: {}", e))),
    };
    
    // Collect metrics with timeout protection
    let local_metrics = match tokio::time::timeout(
        Duration::from_secs(10),
        collect_local_metrics(repo_path)
    ).await {
        Ok(Some(metrics)) => metrics,
        Ok(None) => return Err(SearchError::LocalAnalysisError("Metrics collection failed".into())),
        Err(_) => return Err(SearchError::TimeoutError {
            operation: "metrics_collection".into(),
            duration: Duration::from_secs(10),
        }),
    };
    
    // Calculate scores from metrics
    let readme_score = local_metrics.readme_quality.quality_score;
    let coverage_score = local_metrics.test_metrics.test_coverage_estimate;
    let overall_local = (readme_score + coverage_score) / 2.0;
    
    Ok(LocalScores {
        overall_local,
        readme_score,
        coverage_score,
    })
}
```

### Pattern 2: Directory Traversal with walkdir

```rust
use walkdir::WalkDir;

async fn collect_structure_metrics(repo_path: &Path) -> Option<StructureMetrics> {
    let mut file_count = 0;
    let mut dir_count = 0;
    let mut max_depth = 0;
    let mut root_files = Vec::new();
    
    // Walk directory tree
    for entry in WalkDir::new(repo_path)
        .max_depth(10)
        .into_iter()
        .filter_entry(|e| !is_hidden(e) && !is_git_dir(e))
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_dir() {
            dir_count += 1;
        } else {
            file_count += 1;
        }
        
        max_depth = max_depth.max(entry.depth());
        
        // Collect root-level files
        if entry.depth() == 1 {
            if let Some(name) = entry.file_name().to_str() {
                root_files.push(name.to_string());
            }
        }
    }
    
    // Detect standard directories
    let has_src = repo_path.join("src").exists();
    let has_lib = repo_path.join("lib").exists();
    let has_docs = repo_path.join("docs").exists();
    let has_tests = repo_path.join("tests").exists() || repo_path.join("test").exists();
    
    // Detect monorepo structure
    let has_packages = repo_path.join("packages").exists();
    let has_apps = repo_path.join("apps").exists();
    let is_monorepo = has_packages || has_apps;
    
    // Calculate organization score
    let structure_score = calculate_structure_score(
        has_src, has_lib, has_docs, has_tests, is_monorepo, max_depth
    );
    
    Some(StructureMetrics {
        root_files,
        directory_structure_score: structure_score,
        follows_conventions: has_src || has_lib,
        modular_structure: is_monorepo || (has_src && has_lib),
        separation_of_concerns: has_src && (has_tests || has_docs),
        configuration_externalized: root_files.iter().any(|f| 
            f.ends_with(".toml") || f.ends_with(".json") || f.ends_with(".yaml")
        ),
    })
}

fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.file_name()
        .to_str()
        .map(|s| s.starts_with('.'))
        .unwrap_or(false)
}

fn is_git_dir(entry: &walkdir::DirEntry) -> bool {
    entry.file_name()
        .to_str()
        .map(|s| s == ".git")
        .unwrap_or(false)
}
```

### Pattern 3: README Analysis with Regex

```rust
use regex::Regex;
use lazy_static::lazy_static;

lazy_static! {
    static ref HEADER_RE: Regex = Regex::new(r"(?m)^#{1,6}\s+(.+)$").unwrap();
    static ref CODE_BLOCK_RE: Regex = Regex::new(r"```[\s\S]*?```").unwrap();
    static ref LINK_RE: Regex = Regex::new(r"\[([^\]]+)\]\(([^)]+)\)").unwrap();
    static ref IMAGE_RE: Regex = Regex::new(r"!\[([^\]]*)\]\(([^)]+)\)").unwrap();
    static ref BADGE_RE: Regex = Regex::new(r"!\[([^\]]*)\]\(https://img\.shields\.io/[^)]+\)").unwrap();
}

async fn collect_readme_metrics(repo_path: &Path) -> Option<ReadmeMetrics> {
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
    
    // Read README content
    let content = tokio::fs::read_to_string(&readme_path).await.ok()?;
    let length = content.len() as u32;
    
    // Count sections (markdown headers)
    let sections_count = HEADER_RE.find_iter(&content).count() as u32;
    
    // Count code blocks
    let code_blocks_count = CODE_BLOCK_RE.find_iter(&content).count() as u32;
    
    // Count links
    let links_count = LINK_RE.find_iter(&content).count() as u32;
    
    // Count images
    let images_count = IMAGE_RE.find_iter(&content).count() as u32;
    
    // Count badges
    let badges_count = BADGE_RE.find_iter(&content).count() as u32;
    
    // Detect key sections (case-insensitive)
    let content_lower = content.to_lowercase();
    let has_toc = content_lower.contains("table of contents") || content_lower.contains("## contents");
    let has_install = content_lower.contains("installation") || content_lower.contains("install");
    let has_usage = content_lower.contains("usage") || content_lower.contains("examples");
    let has_api = content_lower.contains("api") || content_lower.contains("reference");
    let has_license = content_lower.contains("license");
    let has_contributing = content_lower.contains("contributing");
    
    // Calculate quality score (0-100)
    let mut quality_score = 0.0;
    if length > 500 { quality_score += 20.0; }
    if sections_count >= 5 { quality_score += 15.0; }
    if code_blocks_count > 0 { quality_score += 15.0; }
    if has_install { quality_score += 10.0; }
    if has_usage { quality_score += 15.0; }
    if has_api { quality_score += 10.0; }
    if has_license { quality_score += 5.0; }
    if has_contributing { quality_score += 5.0; }
    if badges_count > 0 { quality_score += 5.0; }
    
    Some(ReadmeMetrics {
        exists: true,
        length,
        sections_count,
        code_blocks_count,
        links_count,
        images_count,
        badges_count,
        table_of_contents: has_toc,
        installation_instructions: has_install,
        usage_examples: has_usage,
        api_documentation: has_api,
        license_mentioned: has_license,
        contributing_guidelines: has_contributing,
        quality_score: quality_score.min(100.0),
    })
}
```

### Pattern 4: Parsing Dependency Files

```rust
use serde_json::Value as JsonValue;
use toml::Value as TomlValue;

async fn collect_dependency_metrics(repo_path: &Path) -> Option<DependencyMetrics> {
    let mut total_deps = 0;
    let mut direct_deps = 0;
    let mut dev_deps = 0;
    let mut package_managers = Vec::new();
    let mut lock_files_present = false;
    
    // Check for package.json (npm/yarn)
    if let Ok(content) = tokio::fs::read_to_string(repo_path.join("package.json")).await {
        package_managers.push("npm".to_string());
        
        if let Ok(json) = serde_json::from_str::<JsonValue>(&content) {
            if let Some(deps) = json.get("dependencies").and_then(|v| v.as_object()) {
                direct_deps += deps.len() as u32;
            }
            if let Some(dev) = json.get("devDependencies").and_then(|v| v.as_object()) {
                dev_deps += dev.len() as u32;
            }
        }
        
        if repo_path.join("package-lock.json").exists() || repo_path.join("yarn.lock").exists() {
            lock_files_present = true;
        }
    }
    
    // Check for Cargo.toml (Rust)
    if let Ok(content) = tokio::fs::read_to_string(repo_path.join("Cargo.toml")).await {
        package_managers.push("cargo".to_string());
        
        if let Ok(toml) = content.parse::<TomlValue>() {
            if let Some(deps) = toml.get("dependencies").and_then(|v| v.as_table()) {
                direct_deps += deps.len() as u32;
            }
            if let Some(dev) = toml.get("dev-dependencies").and_then(|v| v.as_table()) {
                dev_deps += dev.len() as u32;
            }
        }
        
        if repo_path.join("Cargo.lock").exists() {
            lock_files_present = true;
        }
    }
    
    // Check for requirements.txt (Python)
    if let Ok(content) = tokio::fs::read_to_string(repo_path.join("requirements.txt")).await {
        package_managers.push("pip".to_string());
        direct_deps += content.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count() as u32;
    }
    
    // Check for go.mod (Go)
    if let Ok(_) = tokio::fs::read_to_string(repo_path.join("go.mod")).await {
        package_managers.push("go".to_string());
        if repo_path.join("go.sum").exists() {
            lock_files_present = true;
        }
    }
    
    total_deps = direct_deps + dev_deps;
    
    // Calculate freshness score (simplified - would need actual version checking)
    let freshness_score = if lock_files_present { 0.7 } else { 0.5 };
    
    Some(DependencyMetrics {
        total_dependencies: total_deps,
        direct_dependencies: direct_deps,
        dev_dependencies: dev_deps,
        outdated_dependencies: 0, // Would require API calls or cargo-outdated
        vulnerable_dependencies: 0, // Would require security scanning
        dependency_freshness_score: freshness_score,
        package_managers,
        lock_files_present,
    })
}
```

### Pattern 5: CI/CD Detection with YAML Parsing

```rust
use serde_yaml::Value as YamlValue;

async fn collect_ci_cd_metrics(repo_path: &Path) -> Option<CiCdMetrics> {
    let mut has_ci = false;
    let mut ci_providers = Vec::new();
    let mut workflow_files = 0;
    let mut test_automation = false;
    let mut deployment_automation = false;
    
    // GitHub Actions
    let gh_workflows = repo_path.join(".github/workflows");
    if gh_workflows.exists() {
        has_ci = true;
        ci_providers.push("GitHub Actions".to_string());
        
        if let Ok(entries) = tokio::fs::read_dir(&gh_workflows).await {
            let mut entries = entries;
            while let Ok(Some(entry)) = entries.next_entry().await {
                if entry.path().extension().and_then(|s| s.to_str()) == Some("yml") 
                    || entry.path().extension().and_then(|s| s.to_str()) == Some("yaml") {
                    workflow_files += 1;
                    
                    // Parse workflow to detect features
                    if let Ok(content) = tokio::fs::read_to_string(entry.path()).await {
                        if let Ok(yaml) = serde_yaml::from_str::<YamlValue>(&content) {
                            let yaml_str = content.to_lowercase();
                            if yaml_str.contains("test") || yaml_str.contains("pytest") || yaml_str.contains("cargo test") {
                                test_automation = true;
                            }
                            if yaml_str.contains("deploy") || yaml_str.contains("release") {
                                deployment_automation = true;
                            }
                        }
                    }
                }
            }
        }
    }
    
    // GitLab CI
    if repo_path.join(".gitlab-ci.yml").exists() {
        has_ci = true;
        ci_providers.push("GitLab CI".to_string());
        workflow_files += 1;
    }
    
    // CircleCI
    if repo_path.join(".circleci/config.yml").exists() {
        has_ci = true;
        ci_providers.push("CircleCI".to_string());
        workflow_files += 1;
    }
    
    // Travis CI
    if repo_path.join(".travis.yml").exists() {
        has_ci = true;
        ci_providers.push("Travis CI".to_string());
        workflow_files += 1;
    }
    
    // Jenkins
    if repo_path.join("Jenkinsfile").exists() {
        has_ci = true;
        ci_providers.push("Jenkins".to_string());
        workflow_files += 1;
    }
    
    Some(CiCdMetrics {
        has_ci,
        ci_providers,
        workflow_files,
        build_status: "unknown".to_string(),
        test_automation,
        deployment_automation,
        code_quality_checks: false, // Would need deeper parsing
        security_scanning: repo_path.join(".github/dependabot.yml").exists(),
        dependency_updates: repo_path.join(".github/dependabot.yml").exists(),
        release_automation: deployment_automation,
    })
}
```

### Pattern 6: Test Metrics Collection

```rust
async fn collect_test_metrics(repo_path: &Path) -> Option<TestMetrics> {
    let mut test_files_count = 0;
    let mut test_lines = 0;
    let mut test_frameworks = Vec::new();
    let mut has_unit_tests = false;
    let mut has_integration_tests = false;
    let mut has_e2e_tests = false;
    
    // Common test directory patterns
    let test_dirs = ["test", "tests", "spec", "__tests__", "e2e"];
    
    for dir_name in &test_dirs {
        let test_dir = repo_path.join(dir_name);
        if test_dir.exists() {
            if *dir_name == "e2e" {
                has_e2e_tests = true;
            } else if *dir_name == "tests" {
                has_integration_tests = true;
            } else {
                has_unit_tests = true;
            }
        }
    }
    
    // Walk repository and find test files
    for entry in WalkDir::new(repo_path)
        .max_depth(8)
        .into_iter()
        .filter_entry(|e| !is_hidden(e) && !is_git_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let file_name = entry.file_name().to_str().unwrap_or("");
        
        // Test file patterns
        if file_name.ends_with("_test.rs") || file_name.ends_with("_test.go")
            || file_name.starts_with("test_") && file_name.ends_with(".py")
            || file_name.ends_with(".spec.js") || file_name.ends_with(".spec.ts")
            || file_name.ends_with(".test.js") || file_name.ends_with(".test.ts")
            || file_name.ends_with("Test.java")
        {
            test_files_count += 1;
            
            // Count lines in test file
            if let Ok(content) = std::fs::read_to_string(entry.path()) {
                test_lines += content.lines().count() as u32;
            }
        }
    }
    
    // Detect test frameworks from config files
    if repo_path.join("package.json").exists() {
        if let Ok(content) = std::fs::read_to_string(repo_path.join("package.json")) {
            if content.contains("\"jest\"") { test_frameworks.push("jest".to_string()); }
            if content.contains("\"mocha\"") { test_frameworks.push("mocha".to_string()); }
            if content.contains("\"jasmine\"") { test_frameworks.push("jasmine".to_string()); }
            if content.contains("\"vitest\"") { test_frameworks.push("vitest".to_string()); }
        }
    }
    
    if repo_path.join("Cargo.toml").exists() {
        test_frameworks.push("cargo test".to_string());
    }
    
    if repo_path.join("pytest.ini").exists() || repo_path.join("setup.py").exists() {
        test_frameworks.push("pytest".to_string());
    }
    
    // Estimate coverage based on test/code ratio (simplified)
    let has_tests = test_files_count > 0;
    let test_coverage_estimate = if has_tests { 0.6 } else { 0.0 };
    let test_to_code_ratio = if has_tests { 0.3 } else { 0.0 };
    
    Some(TestMetrics {
        has_tests,
        test_files_count,
        test_lines,
        test_coverage_estimate,
        test_frameworks,
        integration_tests: has_integration_tests,
        unit_tests: has_unit_tests,
        e2e_tests: has_e2e_tests,
        benchmark_tests: false, // Would need specific detection
        test_to_code_ratio,
    })
}
```

### Pattern 7: Code Quality Metrics

```rust
async fn collect_code_quality_metrics(repo_path: &Path) -> Option<CodeQualityMetrics> {
    let mut total_lines = 0;
    let mut code_lines = 0;
    let mut comment_lines = 0;
    let mut blank_lines = 0;
    let mut files_count = 0;
    let mut languages: HashMap<String, u32> = HashMap::new();
    
    // File extension to language mapping
    let lang_map: HashMap<&str, &str> = [
        ("rs", "Rust"),
        ("js", "JavaScript"),
        ("ts", "TypeScript"),
        ("py", "Python"),
        ("go", "Go"),
        ("java", "Java"),
        ("cpp", "C++"),
        ("c", "C"),
        ("rb", "Ruby"),
        ("php", "PHP"),
    ].iter().cloned().collect();
    
    for entry in WalkDir::new(repo_path)
        .max_depth(10)
        .into_iter()
        .filter_entry(|e| !is_hidden(e) && !is_git_dir(e) && !is_vendor_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        
        // Get file extension
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        
        if let Some(lang) = lang_map.get(ext) {
            *languages.entry(lang.to_string()).or_insert(0) += 1;
            files_count += 1;
            
            // Read file and count lines
            if let Ok(content) = std::fs::read_to_string(path) {
                for line in content.lines() {
                    total_lines += 1;
                    let trimmed = line.trim();
                    
                    if trimmed.is_empty() {
                        blank_lines += 1;
                    } else if trimmed.starts_with("//") || trimmed.starts_with("#") || trimmed.starts_with("/*") {
                        comment_lines += 1;
                    } else {
                        code_lines += 1;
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
    
    let avg_function_length = if files_count > 0 {
        code_lines as f32 / files_count as f32
    } else {
        0.0
    };
    
    Some(CodeQualityMetrics {
        total_lines,
        code_lines,
        comment_lines,
        blank_lines,
        comment_ratio,
        average_function_length: avg_function_length,
        cyclomatic_complexity: 5.0, // Simplified - real calculation is complex
        duplicate_code_ratio: 0.05, // Simplified - would need actual detection
        files_count,
        languages,
    })
}

fn is_vendor_dir(entry: &walkdir::DirEntry) -> bool {
    entry.file_name()
        .to_str()
        .map(|s| s == "node_modules" || s == "vendor" || s == "target")
        .unwrap_or(false)
}
```

### Pattern 8: Documentation and Security Metrics

```rust
async fn collect_documentation_metrics(repo_path: &Path) -> Option<DocumentationMetrics> {
    let has_docs_folder = repo_path.join("docs").exists() || repo_path.join("doc").exists();
    let changelog_exists = repo_path.join("CHANGELOG.md").exists() || repo_path.join("CHANGELOG").exists();
    let contributing_guide = repo_path.join("CONTRIBUTING.md").exists();
    let code_of_conduct = repo_path.join("CODE_OF_CONDUCT.md").exists();
    
    // Count documentation files
    let mut docs_files_count = 0;
    let docs_dir = if repo_path.join("docs").exists() {
        repo_path.join("docs")
    } else if repo_path.join("doc").exists() {
        repo_path.join("doc")
    } else {
        return Some(DocumentationMetrics {
            has_docs_folder,
            docs_files_count: 0,
            api_docs_generated: false,
            changelog_exists,
            contributing_guide,
            code_of_conduct,
            issue_templates: repo_path.join(".github/ISSUE_TEMPLATE").exists(),
            pr_templates: repo_path.join(".github/pull_request_template.md").exists(),
            wiki_pages: 0,
        });
    };
    
    for entry in WalkDir::new(&docs_dir)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            if ext == "md" || ext == "rst" || ext == "adoc" {
                docs_files_count += 1;
            }
        }
    }
    
    Some(DocumentationMetrics {
        has_docs_folder,
        docs_files_count,
        api_docs_generated: docs_dir.join("api").exists(),
        changelog_exists,
        contributing_guide,
        code_of_conduct,
        issue_templates: repo_path.join(".github/ISSUE_TEMPLATE").exists(),
        pr_templates: repo_path.join(".github/pull_request_template.md").exists(),
        wiki_pages: 0, // Would need GitHub API call
    })
}

async fn collect_security_metrics(repo_path: &Path) -> Option<SecurityMetrics> {
    let security_policy = repo_path.join("SECURITY.md").exists();
    let vulnerability_disclosure = security_policy; // Same file typically
    let dependency_scanning = repo_path.join(".github/dependabot.yml").exists();
    
    // Check for security scanning in CI workflows
    let mut secrets_scanning = false;
    let gh_workflows = repo_path.join(".github/workflows");
    if gh_workflows.exists() {
        if let Ok(mut entries) = tokio::fs::read_dir(&gh_workflows).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                if let Ok(content) = tokio::fs::read_to_string(entry.path()).await {
                    let content_lower = content.to_lowercase();
                    if content_lower.contains("codeql") || content_lower.contains("security") {
                        secrets_scanning = true;
                        break;
                    }
                }
            }
        }
    }
    
    Some(SecurityMetrics {
        security_policy,
        vulnerability_disclosure,
        dependency_scanning,
        secrets_scanning,
        signed_commits_ratio: 0.0, // Would require git commit inspection
        security_advisories: 0, // Would need GitHub API
        cve_references: 0, // Would need content scanning
        license_compatibility: repo_path.join("LICENSE").exists(),
    })
}
```

## IMPLEMENTATION PHASES

### Phase 1: Setup and Stubs (1 hour)

1. Add required dependencies to `Cargo.toml`:
   - `serde_yaml = "0.9"`
   - `toml = "0.8"`

2. Add imports to `search_repositories.rs` (after line 32):
   ```rust
   use serde_yaml::Value as YamlValue;
   use toml::Value as TomlValue;
   use walkdir::WalkDir;
   use std::collections::HashMap;
   use std::sync::atomic::AtomicBool;
   ```

3. Create stub `LocalScores` struct (around line 345):
   ```rust
   struct LocalScores {
       overall_local: f32,
       readme_score: f32,
       coverage_score: f32,
   }
   ```

4. Create stub functions in `impl GithubSearch` block (after line 830):
   - `compute_api_metrics()`
   - `local_analysis()`
   - `collect_local_metrics()`
   - All 8 collector functions (returning None initially)

5. Verify code compiles: `cargo check`

### Phase 2: Core Infrastructure (2 hours)

1. Implement `local_analysis()` with repository cloning
2. Implement `collect_local_metrics()` orchestrator
3. Add timeout protection wrapper
4. Wire up to `analyze_repo()` at line 805
5. Test with a small repository

### Phase 3: Implement Simple Collectors (3 hours)

1. `collect_structure_metrics()` - directory scanning
2. `collect_readme_metrics()` - README analysis
3. `collect_security_metrics()` - security file detection
4. Test each collector individually

### Phase 4: Implement Medium Collectors (4 hours)

1. `collect_documentation_metrics()` - docs analysis
2. `collect_ci_cd_metrics()` - CI config detection and parsing
3. `collect_test_metrics()` - test file detection
4. Test complete pipeline

### Phase 5: Implement Complex Collectors (4 hours)

1. `collect_code_quality_metrics()` - comprehensive code analysis
2. `collect_dependency_metrics()` - multi-format parsing
3. Integration testing

### Phase 6: Cleanup and Error Handling (1 hour)

1. Remove "Simplified for now" comment at line 805
2. Add rustdoc comments to all new functions
3. Verify error handling is robust
4. Final integration test

**Total Estimated Time: 15 hours**

## DEFINITION OF DONE

### Must Be Complete

- [ ] Code compiles without errors: `cargo check` passes
- [ ] All 8 metrics collectors implemented and returning populated structs
- [ ] `local_metrics` field populated with real data (not None)
- [ ] Timeout protection implemented (10 second limit)
- [ ] Repository cloning works correctly
- [ ] File traversal respects depth limits
- [ ] README parsing extracts all required fields
- [ ] CI/CD YAML files parsed correctly
- [ ] Dependency files (JSON, TOML) parsed correctly
- [ ] Error handling returns None on failure (doesn't crash)
- [ ] Stub comment removed from line 805
- [ ] Rustdoc comments added to new functions

### Must NOT Be Done

- [ ] NO unit tests written
- [ ] NO integration tests written
- [ ] NO benchmarks written
- [ ] NO extensive documentation files created
- [ ] NO performance optimization beyond basic limits
- [ ] NO metrics categories skipped or left as None

## COMMON PITFALLS TO AVOID

1. **Don't skip vendor directories**: Exclude node_modules, target, vendor from traversal
2. **Don't read huge files**: Limit file size reads to 1MB max
3. **Don't parse every file**: Use sampling for large repositories
4. **Don't block on I/O**: Use async file operations where possible
5. **Don't ignore errors silently**: Log errors even when returning None
6. **Don't forget timeout**: Always wrap long operations with timeouts
7. **Don't assume file encodings**: Handle UTF-8 decode errors gracefully

## REFERENCE LINKS

- Current implementation: [src/search_repositories.rs](../src/search_repositories.rs)
- Dependencies: [Cargo.toml](../Cargo.toml)
- Gitoxide reference: [tmp/gitoxide](../tmp/gitoxide)
- Line 805 (local_metrics stub): [src/search_repositories.rs:805](../src/search_repositories.rs#L805)
- Line 774 (local_analysis call): [src/search_repositories.rs:774](../src/search_repositories.rs#L774)
- LocalMetrics definition: [src/search_repositories.rs:218-227](../src/search_repositories.rs#L218-L227)

## ADDITIONAL NOTES

### Why Not Use Git for File Analysis?

The repository is already cloned to disk, so we use standard filesystem operations rather than git APIs. This is simpler and faster for file content analysis.

### Why Walkdir Instead of gix?

- `walkdir` is purpose-built for filesystem traversal
- `gix` is for git operations, not file analysis
- `walkdir` is already available as a transitive dependency
- Easier to filter and limit depth

### Performance Considerations

- **Large repos**: Implement sampling (analyze max 10,000 files)
- **Deep nesting**: Limit walkdir to max_depth(10)
- **Binary files**: Skip files >1MB
- **Timeout**: Hard limit of 10 seconds for entire metrics collection
- **Async I/O**: Use tokio::fs for file reads where beneficial

### Scoring Algorithms

Most metrics use simple heuristics:
- README quality: Weighted sum of features present
- Test coverage: test_lines / (test_lines + code_lines)
- Structure score: Presence of standard directories
- Documentation score: File count and standard files present

These are estimates, not precise measurements. The goal is reasonable signal, not perfection.
