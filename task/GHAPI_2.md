# GHAPI_2: Create GitHub Module Infrastructure

## OBJECTIVE

Create the `src/github/` module with error types, utilities, and module root to support 23 GitHub API operation files that are **already written** and waiting for this infrastructure.

This task creates the infrastructure that all GitHub operations depend on:
- **GitHubError enum** for error handling across all 23 operations
- **spawn_task utility** for async operations (used by 16 non-streaming operations)
- **Module root** for organization and exports

## BACKGROUND CONTEXT

All 23 GitHub API operation files already exist in `src/` but **cannot compile** because they import from `crate::github` which doesn't exist yet:

```rust
use crate::github::{error::GitHubError, util::spawn_task};
```

This task creates the missing `src/github/` module to unblock these operations.

### The 23 GitHub Operations

**Non-streaming operations (16 files)** - use `spawn_task` and return `AsyncTask<Result<T, GitHubError>>`:
1. [src/add_issue_comment.rs](../src/add_issue_comment.rs)
2. [src/add_pull_request_review_comment.rs](../src/add_pull_request_review_comment.rs)
3. [src/create_branch.rs](../src/create_branch.rs)
4. [src/create_issue.rs](../src/create_issue.rs)
5. [src/create_or_update_file.rs](../src/create_or_update_file.rs)
6. [src/create_pull_request.rs](../src/create_pull_request.rs)
7. [src/create_pull_request_review.rs](../src/create_pull_request_review.rs)
8. [src/create_repository.rs](../src/create_repository.rs)
9. [src/fork_repository.rs](../src/fork_repository.rs)
10. [src/get_file_contents.rs](../src/get_file_contents.rs)
11. [src/get_issue.rs](../src/get_issue.rs)
12. [src/get_pull_request_status.rs](../src/get_pull_request_status.rs)
13. [src/push_files.rs](../src/push_files.rs)
14. [src/request_copilot_review.rs](../src/request_copilot_review.rs)
15. [src/update_issue.rs](../src/update_issue.rs)
16. [src/update_pull_request.rs](../src/update_pull_request.rs)

**Streaming operations (7 files)** - use `EmitterBuilder` and return `AsyncStream<Result<T, GitHubError>>`:
1. [src/get_issue_comments.rs](../src/get_issue_comments.rs)
2. [src/get_pull_request_comments.rs](../src/get_pull_request_comments.rs)
3. [src/get_pull_request_files.rs](../src/get_pull_request_files.rs)
4. [src/get_pull_request_reviews.rs](../src/get_pull_request_reviews.rs)
5. [src/list_issues.rs](../src/list_issues.rs)
6. [src/search_issues.rs](../src/search_issues.rs)
7. [src/search_repositories.rs](../src/search_repositories.rs) - **846 lines with caching, rate limiting, and local analysis**

### Dependencies Already Available

From [Cargo.toml](../Cargo.toml):
```toml
octocrab    = "0.47.0"  # GitHub API client library
thiserror   = "2.0.17"  # Error derive macros
tokio       = { version = "1.47", features = ["rt", "rt-multi-thread", "macros", "sync"] }
futures     = "0.3"
```

### Existing Infrastructure

The [src/async_task.rs](../src/async_task.rs) module (207 lines) provides:
- `AsyncTask<T>` - Single-result async operation using oneshot channels
- `AsyncStream<T>` - Multi-result streaming using unbounded mpsc channels
- `EmitterBuilder<T, E>` - Batch-to-stream conversion for paginated API results

## WHAT TO CREATE

Create three files in `src/github/`:

### Directory Structure
```
src/github/
├── error.rs    (~50 lines) - Error types
├── util.rs     (~30 lines) - Async utilities
└── mod.rs      (~45 lines) - Module root
```

---

## SUBTASK 1: Create GitHub Directory

**Command:**
```bash
mkdir -p src/github
```

**Why:** Houses all GitHub infrastructure code.

**Verification:** `ls -la src/github/` shows directory exists.

---

## SUBTASK 2: Create error.rs - GitHub Error Types

**File:** `src/github/error.rs` (NEW FILE)

**Purpose:** Provides `GitHubError` enum imported by all 23 GitHub operations.

**What to create:**

```rust
//! GitHub API error types

use thiserror::Error;

/// Error types for GitHub API operations
#[derive(Debug, Error)]
pub enum GitHubError {
    /// Octocrab library error
    #[error("Octocrab error: {0}")]
    Octocrab(#[from] octocrab::Error),

    /// Generic GitHub API error
    #[error("GitHub API error: {0}")]
    Api(String),

    /// Invalid input parameters
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    /// Resource not found (404)
    #[error("Resource not found: {0}")]
    NotFound(String),

    /// Authentication required or failed
    #[error("Authentication required")]
    AuthRequired,

    /// Rate limit exceeded
    #[error("Rate limit exceeded")]
    RateLimitExceeded,
}

// Convenience conversions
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

**Why this design:**
- All 23 GitHub operations import `crate::github::error::GitHubError`
- `#[from] octocrab::Error` enables automatic conversion with `?` operator
- Covers common GitHub API scenarios: 404 (NotFound), 401 (AuthRequired), 429 (RateLimitExceeded)
- String conversions allow `.map_err(GitHubError::from)` pattern

**Usage pattern from [src/create_issue.rs](../src/create_issue.rs:4-5,33):**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn create_issue(...) -> AsyncTask<Result<Issue, GitHubError>> {
    spawn_task(async move {
        // ...
        Ok(req.send().await.map_err(GitHubError::from)?)
        //                    ^^^^^^^^^^^^^^^^^^^^^ - converts octocrab::Error
    })
}
```

**Usage pattern from [src/add_issue_comment.rs](../src/add_issue_comment.rs:4-5,21-25):**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn add_issue_comment(...) -> AsyncTask<Result<Comment, GitHubError>> {
    spawn_task(async move {
        let comment = inner
            .issues(&owner, &repo)
            .create_comment(issue_number, body)
            .await
            .map_err(GitHubError::from)?;  // <-- Automatic error conversion
        Ok(comment)
    })
}
```

**Verification:** 
```bash
cat src/github/error.rs | grep "pub enum GitHubError"
grep "#\[error" src/github/error.rs | wc -l  # Should be 6
```

---

## SUBTASK 3: Create util.rs - Async Task Spawning

**File:** `src/github/util.rs` (NEW FILE)

**Purpose:** Provides `spawn_task` function used by 16 non-streaming GitHub operations.

**What to create:**

```rust
//! GitHub API utilities

use crate::async_task::AsyncTask;
use std::future::Future;

/// Spawn an async task for GitHub API operations.
///
/// This is a convenience wrapper around AsyncTask::spawn_async
/// that maintains API consistency with Git operations.
///
/// # Example
/// ```rust,no_run
/// use crate::github::{GitHubError, util::spawn_task};
/// use std::sync::Arc;
///
/// fn my_github_op(client: Arc<octocrab::Octocrab>) -> AsyncTask<Result<String, GitHubError>> {
///     spawn_task(async move {
///         let result = client.current().user().await?;
///         Ok(result.login)
///     })
/// }
/// ```
#[inline]
pub fn spawn_task<T, F>(work: F) -> AsyncTask<T>
where
    T: Send + 'static,
    F: Future<Output = T> + Send + 'static,
{
    AsyncTask::spawn_async(work)
}
```

**Why this design:**
- 16 non-streaming GitHub operations use `crate::github::util::spawn_task`
- Thin wrapper around `AsyncTask::spawn_async` from [src/async_task.rs](../src/async_task.rs:53-64)
- `#[inline]` attribute ensures zero-cost abstraction (no function call overhead)
- Could be extended with GitHub-specific telemetry/logging in future
- Maintains naming consistency with Git operations pattern

**Relationship to AsyncTask:**

`spawn_task` wraps [AsyncTask::spawn_async](../src/async_task.rs:53-64):
```rust
// From src/async_task.rs
impl<T> AsyncTask<T> {
    pub fn spawn_async<F>(future: F) -> Self
    where
        F: Future<Output = T> + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        tokio::task::spawn(async move {
            let _ = tx.send(future.await);
        });
        Self::new(rx)
    }
}
```

**Usage pattern from [src/create_pull_request.rs](../src/create_pull_request.rs:4-5,25-42):**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn create_pull_request(...) -> AsyncTask<Result<PullRequest, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());
    let title = title.into();
    let head = head.into();
    let base = base.into();

    spawn_task(async move {  // <-- Spawns async work
        let mut req = inner
            .pulls(&owner, &repo)
            .create(&head, &base, &title)
            .body(body.unwrap_or_default());

        if let Some(d) = draft {
            req = req.draft(d);
        }
        if let Some(mcm) = maintainer_can_modify {
            req = req.maintainer_can_modify(mcm);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
```

**Verification:**
```bash
grep "pub fn spawn_task" src/github/util.rs
grep "AsyncTask::spawn_async" src/github/util.rs
```

---

## SUBTASK 4: Create mod.rs - Module Root

**File:** `src/github/mod.rs` (NEW FILE)

**Purpose:** Declares github submodules and exports key types for convenience.

**What to create:**

```rust
//! GitHub API operations module
//!
//! This module provides GitHub API functionality using the octocrab library.
//! All operations are async and return AsyncTask or AsyncStream for consistency
//! with the Git operations API.
//!
//! # Architecture
//!
//! - `error`: GitHub-specific error types
//! - `util`: Helper functions for spawning async tasks
//!
//! # Usage
//!
//! ```rust,no_run
//! use gitgix::*;
//! use octocrab::Octocrab;
//! use std::sync::Arc;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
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
//!     Ok(())
//! }
//! ```

pub mod error;
pub mod util;

pub use error::GitHubError;
pub use util::spawn_task;

/// Result type alias for GitHub operations
pub type GitHubResult<T> = Result<T, GitHubError>;
```

**Why this design:**
- Declares the github submodules (error, util)
- Exports `GitHubError` and `spawn_task` for convenience imports
- Provides `GitHubResult<T>` type alias for cleaner function signatures
- Documents usage pattern for library users
- Module-level docs explain architecture and relationship to AsyncTask/AsyncStream

**Note:** The 23 GitHub operation files will be integrated into [src/lib.rs](../src/lib.rs) in task GHAPI_3, not in this module.

**Verification:**
```bash
cat src/github/mod.rs | grep "pub mod"
grep "pub use" src/github/mod.rs
grep "pub type GitHubResult" src/github/mod.rs
```

---

## IMPLEMENTATION NOTES

### Current State Analysis

**From [src/lib.rs](../src/lib.rs:12-40):**
- GitHub module is NOT declared yet (no `pub mod github;`)
- Only Git operations are exported (add, branch, checkout, clone, commit, fetch, log, merge, open)
- AsyncTask infrastructure already exists and is re-exported

**After this task:**
- `src/github/` module will exist with error types and utilities
- GitHub operations still won't compile until GHAPI_3 adds `pub mod github;` to lib.rs
- But the core infrastructure will be ready

### Why spawn_task Exists

The `spawn_task` function serves several purposes:

1. **API Consistency**: Matches the pattern used by Git operations
2. **Future Extension**: Placeholder for GitHub-specific telemetry, rate limiting, or logging
3. **Naming Clarity**: Makes it clear this is for GitHub operations vs generic async work
4. **Zero Cost**: The `#[inline]` attribute ensures no runtime overhead

### Error Handling Pattern

All GitHub operations follow this error handling pattern:

```rust
// Pattern 1: Direct error conversion
.await.map_err(GitHubError::from)?

// Pattern 2: Wrap in Ok() for AsyncTask
Ok(result.await.map_err(GitHubError::from)?)
```

This works because:
1. `GitHubError` has `#[from] octocrab::Error` 
2. String conversions are implemented for convenience
3. The `?` operator handles the conversion automatically

### Streaming Operations Don't Use spawn_task

The 7 streaming operations use `EmitterBuilder` directly from [src/async_task.rs](../src/async_task.rs:107-172) instead of `spawn_task`:

```rust
// From src/get_pull_request_comments.rs
use crate::async_task::{AsyncStream, EmitterBuilder};
use crate::github::error::GitHubError;

pub fn get_pull_request_comments(...) -> AsyncStream<Result<ReviewComment, GitHubError>> {
    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            // Fetch all pages into Vec
            let mut comments = Vec::new();
            // ... pagination logic ...
            Ok(comments)
        })
    }));
    builder.emit(|v| v, |_| {})
}
```

This pattern:
1. Fetches all pages of results into a Vec
2. Streams them one at a time to the caller
3. Handles errors through `Result<T, GitHubError>`
4. Uses the same error types but different task mechanism

---

## DEFINITION OF DONE

- [ ] `src/github/` directory exists
- [ ] `src/github/error.rs` exists with `GitHubError` enum (6 variants: Octocrab, Api, InvalidInput, NotFound, AuthRequired, RateLimitExceeded)
- [ ] `src/github/util.rs` exists with `spawn_task` function
- [ ] `src/github/mod.rs` exists with submodule declarations (`pub mod error; pub mod util;`)
- [ ] All files have proper documentation comments with examples
- [ ] `cargo check` compiles github module without errors (though GitHub operations still won't compile until lib.rs integration)

## VERIFICATION COMMANDS

```bash
# Verify directory structure
ls -la src/github/
# Expected output: error.rs  mod.rs  util.rs

# Verify file line counts
wc -l src/github/*.rs
# error.rs: ~50 lines, util.rs: ~30 lines, mod.rs: ~45 lines

# Verify GitHubError has all 6 variants
grep "pub enum GitHubError" src/github/error.rs
grep "#\[error" src/github/error.rs | wc -l
# Should output: 6

# Verify spawn_task exists and is inline
grep "pub fn spawn_task" src/github/util.rs
grep "#\[inline\]" src/github/util.rs

# Verify module exports
grep "pub use" src/github/mod.rs
grep "pub mod" src/github/mod.rs

# Check compilation (module compiles, operations won't until GHAPI_3)
cargo check --lib 2>&1 | grep -E "(error|warning)" | head -20
```

---

## WHAT CHANGES IN src/

**Files to create:**
1. `src/github/error.rs` (NEW)
2. `src/github/util.rs` (NEW)
3. `src/github/mod.rs` (NEW)

**Files NOT modified:**
- [src/lib.rs](../src/lib.rs) - Will be modified in GHAPI_3 to add `pub mod github;`
- All 23 GitHub operation files - Already written, waiting for this infrastructure
- [src/async_task.rs](../src/async_task.rs) - No changes needed

**Current state:** GitHub operations have compile errors because `crate::github` doesn't exist
**After this task:** GitHub module infrastructure exists but isn't integrated into lib.rs yet
**After GHAPI_3:** Everything compiles and GitHub operations are accessible

---

## CONSTRAINTS

- **NO TESTS:** Do not write unit tests for the github module
- **NO BENCHMARKS:** Do not write benchmarks for error types or utilities  
- **NO DOCUMENTATION:** Do not create separate documentation files
- **FOCUS:** Only create the three files in `src/github/` - do not modify lib.rs or any other files

---

## RELATED TASKS

- **GHAPI_3** (Next): Integrate github module into [src/lib.rs](../src/lib.rs) and export all 23 operations
- **Current state**: All 23 GitHub operation files exist but have compile errors
- **This task unblocks**: The GitHub operations to compile when lib.rs integration is done

---

## RESEARCH CITATIONS

### Source Code References
- [src/create_issue.rs](../src/create_issue.rs) - Example non-streaming operation (37 lines)
- [src/add_issue_comment.rs](../src/add_issue_comment.rs) - Example non-streaming operation (27 lines)
- [src/create_pull_request.rs](../src/create_pull_request.rs) - Example non-streaming operation (41 lines)
- [src/get_pull_request_comments.rs](../src/get_pull_request_comments.rs) - Example streaming operation (40 lines)
- [src/search_repositories.rs](../src/search_repositories.rs) - Complex streaming operation (846 lines with caching)
- [src/async_task.rs](../src/async_task.rs) - AsyncTask and EmitterBuilder infrastructure (207 lines)
- [src/lib.rs](../src/lib.rs) - Main library file (231 lines, will integrate github module in GHAPI_3)
- [Cargo.toml](../Cargo.toml) - Dependency configuration

### Key Patterns Found

**Pattern 1: Non-streaming operation structure**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn operation_name(...) -> AsyncTask<Result<T, GitHubError>> {
    let params = params.into();
    spawn_task(async move {
        let result = octocrab_api_call
            .await
            .map_err(GitHubError::from)?;
        Ok(result)
    })
}
```

**Pattern 2: Streaming operation structure**
```rust
use crate::async_task::{AsyncStream, EmitterBuilder};
use crate::github::error::GitHubError;

pub fn operation_name(...) -> AsyncStream<Result<T, GitHubError>> {
    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            let mut items = Vec::new();
            // Pagination logic
            Ok(items)
        })
    }));
    builder.emit(|v| v, |_| {})
}
```

---

## SUMMARY

This task creates a minimal but complete infrastructure module to support 23 already-written GitHub API operations. The three files total ~125 lines of code and provide:

1. **Error handling** via `GitHubError` enum with automatic octocrab error conversion
2. **Async task spawning** via `spawn_task` wrapper for API consistency
3. **Module organization** via mod.rs with convenient re-exports

The design follows the existing patterns in the codebase, integrates cleanly with the AsyncTask/AsyncStream infrastructure, and sets up for easy extension with telemetry or rate limiting in the future.
