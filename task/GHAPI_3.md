# GHAPI_3: Integrate GitHub Operations in lib.rs

## OBJECTIVE

Integrate all 23 GitHub API operations by ensuring they are properly organized in `src/github/` and accessible via `use gitgix::*;`

After this task, all GitHub operations will be fully functional and accessible to library users.

## RESEARCH FINDINGS

**Current State Analysis:**
- ✅ 23 GitHub operation files MOVED to [src/github/](../src/github/) directory
- ✅ [src/github/error.rs](../src/github/error.rs) exists (defines `GitHubError`)
- ✅ [src/github/util.rs](../src/github/util.rs) exists (defines `spawn_task`)
- ✅ [src/github/mod.rs](../src/github/mod.rs) declares all 23 operation modules and re-exports functions
- ✅ [src/lib.rs](../src/lib.rs) declares `pub mod github`
- ✅ [src/lib.rs](../src/lib.rs) re-exports GitHub functions with aliases
- ✅ [Cargo.toml](../Cargo.toml) has `octocrab = "0.47.0"` dependency configured
- ⚠️  Some octocrab model imports may need updates for API compatibility

**Directory Structure (AFTER moving files):**
```
src/
├── github/                          ← GitHub API operations module
│   ├── mod.rs                       ← Declares all submodules
│   ├── error.rs                     ← GitHubError type
│   ├── util.rs                      ← spawn_task helper
│   │
│   ├── add_issue_comment.rs         ← Issues operations
│   ├── create_issue.rs
│   ├── get_issue.rs
│   ├── get_issue_comments.rs
│   ├── list_issues.rs
│   ├── search_issues.rs
│   ├── update_issue.rs
│   │
│   ├── add_pull_request_review_comment.rs  ← PR operations
│   ├── create_pull_request.rs
│   ├── create_pull_request_review.rs
│   ├── get_pull_request_comments.rs
│   ├── get_pull_request_files.rs
│   ├── get_pull_request_reviews.rs
│   ├── get_pull_request_status.rs
│   ├── request_copilot_review.rs
│   ├── update_pull_request.rs
│   │
│   ├── create_branch.rs             ← Repository operations
│   ├── create_or_update_file.rs
│   ├── create_repository.rs
│   ├── fork_repository.rs
│   ├── get_file_contents.rs
│   ├── push_files.rs
│   └── search_repositories.rs
│
├── lib.rs                           ← Declares github module, re-exports
├── add.rs                           ← Git operations (use gix)
├── branch.rs
├── checkout.rs
├── clone.rs
├── commit.rs
├── fetch.rs
├── log.rs
├── merge.rs
└── open.rs
```

**GitHub Operation Pattern:**
All 23 operation files follow this consistent pattern:
```rust
use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::*;
use std::sync::Arc;

pub fn operation_name(
    inner: Arc<octocrab::Octocrab>,  // First param is always GitHub client
    // ... operation-specific parameters
) -> AsyncTask<Result<OctocrabModel, GitHubError>> {
    spawn_task(async move {
        // ... octocrab API calls
    })
}
```

## WHAT WAS DONE

### 1. Moved GitHub Operations to src/github/

**Moved 23 files from `src/` to `src/github/`:**

**Issues (7 files):**
- add_issue_comment.rs
- create_issue.rs
- get_issue.rs
- get_issue_comments.rs
- list_issues.rs
- search_issues.rs
- update_issue.rs

**Pull Requests (9 files):**
- add_pull_request_review_comment.rs
- create_pull_request.rs
- create_pull_request_review.rs
- get_pull_request_comments.rs
- get_pull_request_files.rs
- get_pull_request_reviews.rs
- get_pull_request_status.rs
- request_copilot_review.rs
- update_pull_request.rs

**Repositories (7 files):**
- create_branch.rs
- create_or_update_file.rs
- create_repository.rs
- fork_repository.rs
- get_file_contents.rs
- push_files.rs
- search_repositories.rs

### 2. Updated src/github/mod.rs

**File:** [src/github/mod.rs](../src/github/mod.rs)

Added module declarations and re-exports for all 23 GitHub operations:

```rust
// GitHub API operations - Issues
pub mod add_issue_comment;
pub mod create_issue;
pub mod get_issue;
pub mod get_issue_comments;
pub mod list_issues;
pub mod search_issues;
pub mod update_issue;

// GitHub API operations - Pull Requests
pub mod add_pull_request_review_comment;
pub mod create_pull_request;
pub mod create_pull_request_review;
pub mod get_pull_request_comments;
pub mod get_pull_request_files;
pub mod get_pull_request_reviews;
pub mod get_pull_request_status;
pub mod request_copilot_review;
pub mod update_pull_request;

// GitHub API operations - Repositories
pub mod create_branch;
pub mod create_or_update_file;
pub mod create_repository;
pub mod fork_repository;
pub mod get_file_contents;
pub mod push_files;
pub mod search_repositories;

// Re-export all operation functions
pub use add_issue_comment::add_issue_comment;
pub use create_issue::create_issue;
// ... (all 23 operations)
```

### 3. Updated src/lib.rs

**File:** [src/lib.rs](../src/lib.rs)

**Added github module declaration:**
```rust
pub mod log;
pub mod merge;
pub mod open;

// GitHub API module
pub mod github;
```

**Added GitHub re-exports with aliases:**
```rust
// Re-export GitHub API types and operations
pub use github::{
    GitHubError, GitHubResult,
    // Issues
    add_issue_comment, create_issue, get_issue, get_issue_comments, list_issues, search_issues,
    update_issue,
    // Pull Requests
    add_pull_request_review_comment, create_pull_request, create_pull_request_review,
    get_pull_request_comments, get_pull_request_files, get_pull_request_reviews,
    get_pull_request_status, request_copilot_review, update_pull_request,
    // Repositories (with aliases to avoid conflicts)
    create_branch as create_github_branch, create_or_update_file, create_repository,
    fork_repository, get_file_contents, push_files as github_push_files, search_repositories,
};
```

**Why aliases?**
- `create_branch` → `create_github_branch`: Avoids conflict with Git's `branch` module
- `push_files` → `github_push_files`: Distinguishes GitHub file commits from Git push

## ARCHITECTURAL DECISIONS

### Separation of Concerns

**Git Operations (use gix library):**
- Location: `src/*.rs` files (add.rs, branch.rs, checkout.rs, etc.)
- Work with local Git repositories
- Use `gix::Repository` and `RepoHandle`
- Return `GitResult<T>` with `GitError`

**GitHub Operations (use octocrab library):**
- Location: `src/github/*.rs` files
- Work with GitHub API via HTTP
- Use `Arc<octocrab::Octocrab>` client
- Return `GitHubResult<T>` with `GitHubError`

### Module Organization

```
gitgix (crate root)
├── async_task (EmitterBuilder, AsyncTask, AsyncStream)
├── github (GitHub API operations)
│   ├── error (GitHubError)
│   ├── util (spawn_task)
│   ├── Issues (7 operations)
│   ├── Pull Requests (9 operations)
│   └── Repositories (7 operations)
└── Git operations (add, branch, checkout, clone, commit, fetch, log, merge, open)
```

## USAGE EXAMPLE

After this integration, GitHub operations are accessible at crate root:

```rust
use gitgix::{
    // GitHub operations
    create_issue, 
    add_issue_comment,
    create_pull_request,
    create_github_branch,  // Note: aliased
    fork_repository,
    GitHubError,
    GitHubResult,
    // Git operations
    clone_repo,
    add,
    commit,
};

use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // GitHub API client
    let github = Arc::new(octocrab::Octocrab::builder()
        .personal_token(std::env::var("GITHUB_TOKEN")?)
        .build()?);
    
    // Create an issue via GitHub API
    let issue_task = create_issue(
        github.clone(),
        "owner",
        "repo",
        "Bug report",
        Some("Description".to_string()),
        None,
        None,
    );
    let issue = issue_task.execute().await?;
    
    // Add a comment via GitHub API
    let comment_task = add_issue_comment(
        github.clone(),
        "owner",
        "repo",
        issue.number as u64,
        "Thanks for reporting!",
    );
    comment_task.execute().await?;
    
    // Clone repository locally with Git
    let clone_task = clone_repo("https://github.com/owner/repo", "/tmp/repo", None);
    clone_task.execute().await?;
    
    Ok(())
}
```

## REMAINING WORK

### Octocrab API Compatibility Issues

Some octocrab model imports need updates for v0.47.0 compatibility:

**Files with import issues:**
1. `add_issue_comment.rs` - `octocrab::models::Comment` → `octocrab::models::issues::Comment`
2. `get_issue_comments.rs` - `octocrab::models::Comment` → `octocrab::models::issues::Comment`
3. `create_pull_request_review.rs` - `ReviewEvent` not found
4. `get_pull_request_files.rs` - `octocrab::models::pulls::File` not found
5. `get_pull_request_status.rs` - `CommitStatus` → `CombinedStatus`
6. `create_or_update_file.rs` - `FileUpdateResponse` not found
7. `search_repositories.rs` - doc comment issue at line 1642

**Fix pattern:**
Check octocrab v0.47.0 documentation for correct import paths:
```rust
// OLD (might be wrong)
use octocrab::models::Comment;

// NEW (check octocrab docs)
use octocrab::models::issues::Comment;
```

## VERIFICATION COMMANDS

```bash
# Verify github directory structure
ls -la src/github/*.rs | wc -l
# Should show 26 files (23 operations + error.rs + util.rs + mod.rs)

# Verify github module declared in lib.rs
grep "^pub mod github" src/lib.rs

# Verify GitHub re-exports in lib.rs
grep -A 10 "Re-export GitHub API" src/lib.rs

# Count GitHub operations in github/mod.rs
grep "^pub mod" src/github/mod.rs | wc -l
# Should be 25 (23 operations + error + util)

# Verify aliases exist in lib.rs
grep "create_github_branch" src/lib.rs
grep "github_push_files" src/lib.rs

# Check compilation (may have octocrab API issues)
cargo check 2>&1 | head -50
```

## DEFINITION OF DONE

- [x] All 23 GitHub operation files moved to `src/github/`
- [x] `src/github/mod.rs` declares all 23 operation modules
- [x] `src/github/mod.rs` re-exports all 23 functions
- [x] `src/lib.rs` declares `pub mod github`
- [x] `src/lib.rs` re-exports `GitHubError` and `GitHubResult`
- [x] `src/lib.rs` re-exports all 23 GitHub functions
- [x] Aliases applied: `create_github_branch` and `github_push_files`
- [ ] Fix octocrab model import issues (in progress)
- [ ] `cargo check` passes with zero errors (blocked by octocrab imports)

## CONSTRAINTS

- **NO TESTS:** Do not add unit tests (per user requirements)
- **NO BENCHMARKS:** Do not add benchmarks (per user requirements)  
- **NO DOCUMENTATION:** Do not add extensive documentation beyond code comments
- **FOCUS:** Organize GitHub operations in src/github/ module
- **NO DUPLICATION:** All implementations already exist

## NOTES

- GitHub operations are now properly separated from Git operations
- The module structure clearly distinguishes API operations (GitHub) from local operations (Git)
- Aliases prevent naming conflicts between Git and GitHub operations
- Organization by category (Issues/PRs/Repos) mirrors GitHub API structure
- All GitHub operations use `Arc<Octocrab>` → `AsyncTask<Result<Model, GitHubError>>`
- Octocrab v0.47.0 may have API changes requiring import path updates

## REFERENCE: FILE LOCATIONS

**GitHub Infrastructure:**
- [src/github/mod.rs](../src/github/mod.rs) - Module declarations
- [src/github/error.rs](../src/github/error.rs) - GitHubError type
- [src/github/util.rs](../src/github/util.rs) - spawn_task helper

**GitHub Issues Operations (7):**
- [src/github/add_issue_comment.rs](../src/github/add_issue_comment.rs)
- [src/github/create_issue.rs](../src/github/create_issue.rs)
- [src/github/get_issue.rs](../src/github/get_issue.rs)
- [src/github/get_issue_comments.rs](../src/github/get_issue_comments.rs)
- [src/github/list_issues.rs](../src/github/list_issues.rs)
- [src/github/search_issues.rs](../src/github/search_issues.rs)
- [src/github/update_issue.rs](../src/github/update_issue.rs)

**GitHub Pull Requests Operations (9):**
- [src/github/add_pull_request_review_comment.rs](../src/github/add_pull_request_review_comment.rs)
- [src/github/create_pull_request.rs](../src/github/create_pull_request.rs)
- [src/github/create_pull_request_review.rs](../src/github/create_pull_request_review.rs)
- [src/github/get_pull_request_comments.rs](../src/github/get_pull_request_comments.rs)
- [src/github/get_pull_request_files.rs](../src/github/get_pull_request_files.rs)
- [src/github/get_pull_request_reviews.rs](../src/github/get_pull_request_reviews.rs)
- [src/github/get_pull_request_status.rs](../src/github/get_pull_request_status.rs)
- [src/github/request_copilot_review.rs](../src/github/request_copilot_review.rs)
- [src/github/update_pull_request.rs](../src/github/update_pull_request.rs)

**GitHub Repositories Operations (7):**
- [src/github/create_branch.rs](../src/github/create_branch.rs)
- [src/github/create_or_update_file.rs](../src/github/create_or_update_file.rs)
- [src/github/create_repository.rs](../src/github/create_repository.rs)
- [src/github/fork_repository.rs](../src/github/fork_repository.rs)
- [src/github/get_file_contents.rs](../src/github/get_file_contents.rs)
- [src/github/push_files.rs](../src/github/push_files.rs)
- [src/github/search_repositories.rs](../src/github/search_repositories.rs)

## DEPENDENCIES

From [Cargo.toml](../Cargo.toml):
- `octocrab = "0.47.0"` ✓ Configured
- `tokio = { version = "1.47", features = ["rt", "rt-multi-thread", "macros", "sync", "fs"] }` ✓ Configured
- `thiserror = "2.0.17"` ✓ Configured for error types

## NEXT STEPS

1. Fix octocrab model import paths to match v0.47.0 API
2. Fix doc comment issue in search_repositories.rs line 1642
3. Verify `cargo check` passes
4. Test GitHub operations with real API calls