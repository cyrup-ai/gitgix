# GHAPI_2: Create GitHub Module Infrastructure

## OBJECTIVE

Create the `src/github/` module with error types, utilities, and module root to support 23 GitHub API operation files.

This task creates the infrastructure that all GitHub operations depend on:
- GitHubError enum for error handling
- spawn_task utility for async operations
- Module root for organization and exports

## SUBTASK 1: Create GitHub Directory

**Command:**
```bash
mkdir -p src/github
```

**Why:** Houses all GitHub infrastructure code.

**Verification:** `ls -la src/github/` shows directory exists.

## SUBTASK 2: Create error.rs - GitHub Error Types

**File:** `src/github/error.rs` (NEW FILE)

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

**Why:** 
- All 23 GitHub operations import `crate::github::error::GitHubError`
- Provides proper error handling for octocrab library errors
- Covers common GitHub API error scenarios (404, 401, 429)
- String conversions for convenience

**Usage pattern from [src/create_issue.rs](../src/create_issue.rs):**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn create_issue(...) -> AsyncTask<Result<Issue, GitHubError>> {
    spawn_task(async move {
        // ...
        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
```

**Verification:** `cat src/github/error.rs` shows GitHubError enum with all variants.

## SUBTASK 3: Create util.rs - Async Task Spawning

**File:** `src/github/util.rs` (NEW FILE)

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

**Why:**
- 17 non-streaming GitHub operations use `crate::github::util::spawn_task`
- Thin wrapper around AsyncTask::spawn_async for naming consistency
- Inline for zero-cost abstraction
- Could be extended with GitHub-specific telemetry in future

**Usage pattern from [src/add_issue_comment.rs](../src/add_issue_comment.rs):**
```rust
use crate::github::{error::GitHubError, util::spawn_task};

pub fn add_issue_comment(...) -> AsyncTask<Result<Comment, GitHubError>> {
    spawn_task(async move {
        let comment = inner
            .issues(&owner, &repo)
            .create_comment(issue_number, body)
            .await
            .map_err(GitHubError::from)?;
        Ok(comment)
    })
}
```

**Verification:** `cat src/github/util.rs` shows spawn_task function.

## SUBTASK 4: Create mod.rs - Module Root

**File:** `src/github/mod.rs` (NEW FILE)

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

**Why:**
- Declares the github submodules (error, util)
- Exports key types for convenience
- Provides GitHubResult<T> type alias
- Documents usage pattern for library users

**Verification:** `cat src/github/mod.rs` shows module declarations and exports.

## DEFINITION OF DONE

- [ ] `src/github/` directory exists
- [ ] `src/github/error.rs` exists with GitHubError enum (6 variants)
- [ ] `src/github/util.rs` exists with spawn_task function
- [ ] `src/github/mod.rs` exists with submodule declarations and exports
- [ ] All files have proper documentation comments
- [ ] `cargo check` compiles github module without errors

## VERIFICATION COMMANDS

```bash
# Verify directory structure
ls -la src/github/
# Should show: error.rs  mod.rs  util.rs

# Verify file contents
wc -l src/github/*.rs
# error.rs: ~50 lines, util.rs: ~30 lines, mod.rs: ~45 lines

# Verify GitHubError variants
grep "pub enum GitHubError" src/github/error.rs
grep "#\[error" src/github/error.rs | wc -l
# Should show 6 variants

# Verify spawn_task exists
grep "pub fn spawn_task" src/github/util.rs

# Verify module exports
grep "pub use" src/github/mod.rs

# Check compilation (will have errors from lib.rs not integrating yet)
cargo check 2>&1 | grep "github"
```

## CONSTRAINTS

- **NO TESTS:** Do not write unit tests for the github module
- **NO BENCHMARKS:** Do not write benchmarks for error types or utilities
- **FOCUS:** Only create the three files in src/github/

## NOTES

- These files provide infrastructure for all 23 GitHub operations
- GitHub operations won't be accessible until lib.rs integration (GHAPI_3)
- GitHubError uses thiserror which is already in Cargo.toml
- octocrab 0.47.0 is already in Cargo.toml
- spawn_task design allows future extension for telemetry/logging
- Pattern follows existing Git operation organization in src/