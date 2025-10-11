# Task 07: GitHub API Infrastructure Implementation

## OBJECTIVE

**IMPLEMENT the missing GitHub API infrastructure** to enable all 25+ GitHub operation files that are already written but currently non-functional due to missing dependencies and modules.

## PRIORITY

**CRITICAL** - 25+ GitHub API operation files exist with full implementations but cannot compile due to missing infrastructure.

## CURRENT STATE

### What EXISTS (Fully Implemented GitHub Operations)

**All these files have COMPLETE IMPLEMENTATIONS:**

✅ src/add_issue_comment.rs - Add comment to issue
✅ src/add_pull_request_review_comment.rs - Add PR review comment  
✅ src/create_issue.rs - Create new issue
✅ src/create_pull_request.rs - Create pull request
✅ src/create_pull_request_review.rs - Create PR review
✅ src/create_repository.rs - Create repository
✅ src/fork_repository.rs - Fork repository
✅ src/get_file_contents.rs - Get file from repo
✅ src/get_issue.rs - Get single issue
✅ src/get_issue_comments.rs - Get issue comments
✅ src/get_pull_request_comments.rs - Get PR comments
✅ src/get_pull_request_files.rs - Get PR files
✅ src/get_pull_request_reviews.rs - Get PR reviews
✅ src/get_pull_request_status.rs - Get PR status
✅ src/list_issues.rs - List issues with filters
✅ src/push_files.rs - Push multiple files
✅ src/request_copilot_review.rs - Request Copilot review
✅ src/search_issues.rs - Search issues
✅ src/search_repositories.rs - Search repositories
✅ src/update_issue.rs - Update existing issue
✅ src/update_pull_request.rs - Update existing PR
✅ src/create_or_update_file.rs - Create/update file
✅ src/create_branch.rs - Create branch (GitHub API version)

### What's MISSING (Infrastructure)

❌ **octocrab dependency** - Not in Cargo.toml
❌ **src/github/mod.rs** - Module doesn't exist
❌ **src/github/error.rs** - GitHubError type missing
❌ **src/github/util.rs** - spawn_task helper missing
❌ **lib.rs integration** - GitHub modules not imported/exported

### What All GitHub Files Need

Every GitHub API file imports:
```rust
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::...;
use std::sync::Arc;
```

## IMPLEMENTATION PLAN

### STEP 1: Add octocrab Dependency

**File:** Cargo.toml

**Add to [dependencies]:**
```toml
octocrab = "0.47.0"  # Latest stable version (verified via cargo search)
```

**Verification:**
```bash
cargo update -p octocrab
cargo check 2>&1 | grep octocrab
```

### STEP 2: Create GitHub Error Type

**File:** src/github/error.rs (NEW FILE)

```rust
//! GitHub API error types

use thiserror::Error;

/// Error types for GitHub API operations
#[derive(Debug, Error)]
pub enum GitHubError {
    #[error("Octocrab error: {0}")]
    Octocrab(#[from] octocrab::Error),

    #[error("GitHub API error: {0}")]
    Api(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("Authentication required")]
    AuthRequired,

    #[error("Rate limit exceeded")]
    RateLimitExceeded,
}

impl From<String> for GitHubError {
    fn from(s: String) -> Self {
        GitHubError::Api(s)
    }
}

impl From<&str> for GitHubError {
    fn from(s: &str) -> Self {
        GitHubError::Api(s.to_string())
    }
}
```

### STEP 3: Create GitHub Utilities

**File:** src/github/util.rs (NEW FILE)

```rust
//! GitHub API utilities

use crate::async_task::AsyncTask;
use tokio::sync::oneshot;

/// Spawn a task for GitHub API operations
///
/// Similar to the Git operations spawn pattern but for GitHub API calls.
/// All GitHub operations return AsyncTask for consistent async handling.
pub fn spawn_task<T, F>(work: F) -> AsyncTask<T>
where
    T: Send + 'static,
    F: std::future::Future<Output = T> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {
        let result = work.await;
        let _ = tx.send(result);
    });
    AsyncTask::new(rx)
}
```

### STEP 4: Create GitHub Module

**File:** src/github/mod.rs (NEW FILE)

```rust
//! GitHub API operations module
//!
//! This module provides GitHub API functionality using the octocrab library.
//! All operations are async and return AsyncTask or AsyncStream for consistency
//! with the Git operations API.

pub mod error;
pub mod util;

pub use error::GitHubError;
pub use util::spawn_task;

/// Result type alias for GitHub operations
pub type GitHubResult<T> = Result<T, GitHubError>;
```

### STEP 5: Integrate in lib.rs

**File:** src/lib.rs

**Add GitHub module declaration after Git modules:**

**BEFORE (around line 29):**
```rust
pub mod open;

// Re-export all operation functions
```

**AFTER:**
```rust
pub mod open;

// GitHub API module
pub mod github;

// GitHub API operations
pub mod add_issue_comment;
pub mod add_pull_request_review_comment;
pub mod create_issue;
pub mod create_pull_request;
pub mod create_pull_request_review;
pub mod create_repository;
pub mod fork_repository;
pub mod get_file_contents;
pub mod get_issue;
pub mod get_issue_comments;
pub mod get_pull_request_comments;
pub mod get_pull_request_files;
pub mod get_pull_request_reviews;
pub mod get_pull_request_status;
pub mod list_issues;
pub mod push_files;
pub mod request_copilot_review;
pub mod search_issues;
pub mod search_repositories;
pub mod update_issue;
pub mod update_pull_request;
pub mod create_or_update_file;
pub mod create_branch;

// Re-export all operation functions
```

**Add GitHub re-exports after Git re-exports:**

**BEFORE (around line 42):**
```rust
pub use open::{
    discover_repo, init_bare_repo, init_repo, is_repository, open_repo, probe_repository,
    RepositoryInfo,
};

/// Error types for GitGix operations
```

**AFTER:**
```rust
pub use open::{
    discover_repo, init_bare_repo, init_repo, is_repository, open_repo, probe_repository,
    RepositoryInfo,
};

// Re-export GitHub API operations
pub use github::{GitHubError, GitHubResult};
pub use add_issue_comment::add_issue_comment;
pub use add_pull_request_review_comment::add_pull_request_review_comment;
pub use create_issue::create_issue;
pub use create_pull_request::create_pull_request;
pub use create_pull_request_review::create_pull_request_review;
pub use create_repository::create_repository;
pub use fork_repository::fork_repository;
pub use get_file_contents::get_file_contents;
pub use get_issue::get_issue;
pub use get_issue_comments::get_issue_comments;
pub use get_pull_request_comments::get_pull_request_comments;
pub use get_pull_request_files::get_pull_request_files;
pub use get_pull_request_reviews::get_pull_request_reviews;
pub use get_pull_request_status::get_pull_request_status;
pub use list_issues::list_issues;
pub use push_files::push_files;
pub use request_copilot_review::request_copilot_review;
pub use search_issues::search_issues;
pub use search_repositories::search_repositories;
pub use update_issue::update_issue;
pub use update_pull_request::update_pull_request;
pub use create_or_update_file::create_or_update_file;
pub use create_branch::create_branch;

/// Error types for GitGix operations
```

### STEP 6: Update Module Documentation

**File:** src/lib.rs

**Add GitHub section to module docs:**

```rust
//! ## GitHub API Support
//!
//! In addition to Git operations, this library provides comprehensive GitHub API
//! functionality using the octocrab library. All GitHub operations follow the same
//! async patterns as Git operations.
//!
//! ### GitHub API Usage
//!
//! ```rust,no_run
//! use gitgix::*;
//! use octocrab::Octocrab;
//! use std::sync::Arc;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Initialize octocrab client
//!     let octocrab = Arc::new(Octocrab::builder()
//!         .personal_token("YOUR_TOKEN".to_string())
//!         .build()?);
//!     
//!     // Create an issue
//!     let issue = create_issue(
//!         octocrab.clone(),
//!         "owner",
//!         "repo",
//!         "Issue title",
//!         Some("Issue body".to_string()),
//!         None,
//!         None,
//!     ).await??;
//!     
//!     // Add a comment
//!     add_issue_comment(
//!         octocrab,
//!         "owner",
//!         "repo",
//!         issue.number,
//!         "Comment text",
//!     ).await??;
//!     
//!     Ok(())
//! }
//! ```
```

## DEFINITION OF DONE

### Infrastructure Complete

- [ ] octocrab dependency added to Cargo.toml
- [ ] src/github/ directory created
- [ ] src/github/mod.rs exists and exports error + util
- [ ] src/github/error.rs defines GitHubError with all variants
- [ ] src/github/util.rs implements spawn_task helper
- [ ] All GitHub modules declared in lib.rs
- [ ] All GitHub operations re-exported from lib.rs
- [ ] Module documentation includes GitHub API examples

### Compilation Success

- [ ] `cargo check` passes with NO errors
- [ ] All 25+ GitHub API files compile successfully
- [ ] No "unresolved import `crate::github`" errors
- [ ] No "could not find `octocrab`" errors

### Verification Commands

```bash
# Verify octocrab dependency
cargo tree | grep octocrab

# Verify github module exists
ls src/github/*.rs

# Verify all GitHub files compile
cargo check 2>&1 | grep "Finished"

# Count GitHub operation exports
grep "pub use.*::" src/lib.rs | wc -l  # Should be 33+ (9 git + 24+ github)
```

## SUCCESS CRITERIA

✅ **Dependencies:** octocrab in Cargo.toml and compiles
✅ **Module Structure:** src/github/{mod,error,util}.rs all exist
✅ **Integration:** All GitHub modules imported in lib.rs
✅ **Exports:** All GitHub functions exported from lib.rs
✅ **Compilation:** Zero errors, all files compile
✅ **Documentation:** Module docs include GitHub usage examples
✅ **No Stubs:** All infrastructure is FULLY IMPLEMENTED (no TODOs)

## NOTES

- This task implements ONLY the infrastructure
- The 25+ GitHub operation files already have full implementations
- Once this task completes, ALL GitHub functionality will work
- This is NOT about creating stubs - it's about linking existing code
- Follow the README.md specification for GitHub API support

## RELATED TASKS

- Task 05: Must complete first (integrates runtime for Git operations)
- Task 06: Can verify GitHub operations after this task completes

## ESTIMATED TIME

**2-3 hours** - Straightforward infrastructure setup with clear requirements
