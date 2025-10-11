# GHAPI_3: Integrate GitHub Operations in lib.rs

## OBJECTIVE

Integrate all 23 GitHub API operations into `src/lib.rs` by declaring modules and exporting functions. This makes all GitHub functionality accessible to library users.

After this task, all GitHub operations will be fully functional and accessible via `use gitgix::*;`

## SUBTASK 1: Declare github Module

**File:** [src/lib.rs](../src/lib.rs)

**Location:** After line 28 (`pub mod open;`)

**What to add:**
```rust
// GitHub API infrastructure
pub mod github;
```

**Why:** Declares the github module created in GHAPI_2, making error types and utilities available.

**Verification:** `grep "pub mod github" src/lib.rs` shows the declaration.

## SUBTASK 2: Declare GitHub Operation Modules

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Immediately after the `pub mod github;` line

**What to add:**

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
pub mod create_branch; // Note: GitHub API version (src/branch.rs is Git version)
pub mod create_or_update_file;
pub mod create_repository;
pub mod fork_repository;
pub mod get_file_contents;
pub mod push_files;
pub mod search_repositories;
```

**Why:** 
- Makes all 23 GitHub operation modules visible to the crate
- Organized by category (Issues, Pull Requests, Repositories)
- Comment clarifies create_branch is GitHub API version

**Count:** 23 GitHub operation modules total:
- 7 Issues operations
- 9 Pull Request operations  
- 7 Repository operations

**Verification:** `grep "^pub mod.*issue\|pull_request\|repository\|fork\|search" src/lib.rs | wc -l` shows 23+ lines.

## SUBTASK 3: Re-export GitHub Infrastructure Types

**File:** [src/lib.rs](../src/lib.rs)

**Location:** After Git operation re-exports (after line 42, before `/// Error types for GitGix operations`)

**What to add:**

```rust
// Re-export GitHub API infrastructure
pub use github::{GitHubError, GitHubResult};
```

**Why:** Makes GitHubError and GitHubResult<T> available at crate root for convenience.

**Verification:** `grep "pub use github::" src/lib.rs` shows the export.

## SUBTASK 4: Re-export GitHub Issue Operations

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Immediately after GitHub infrastructure exports

**What to add:**

```rust
// Re-export GitHub API operations - Issues
pub use add_issue_comment::add_issue_comment;
pub use create_issue::create_issue;
pub use get_issue::get_issue;
pub use get_issue_comments::get_issue_comments;
pub use list_issues::list_issues;
pub use search_issues::search_issues;
pub use update_issue::update_issue;
```

**Why:** Exports all 7 issue-related operations to crate root.

**Verification:** `grep "pub use.*issue::" src/lib.rs | wc -l` shows 7 lines.

## SUBTASK 5: Re-export GitHub Pull Request Operations

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Immediately after issue operation exports

**What to add:**

```rust
// Re-export GitHub API operations - Pull Requests
pub use add_pull_request_review_comment::add_pull_request_review_comment;
pub use create_pull_request::create_pull_request;
pub use create_pull_request_review::create_pull_request_review;
pub use get_pull_request_comments::get_pull_request_comments;
pub use get_pull_request_files::get_pull_request_files;
pub use get_pull_request_reviews::get_pull_request_reviews;
pub use get_pull_request_status::get_pull_request_status;
pub use request_copilot_review::request_copilot_review;
pub use update_pull_request::update_pull_request;
```

**Why:** Exports all 9 pull request operations to crate root.

**Verification:** `grep "pub use.*pull_request::" src/lib.rs | wc -l` shows 9 lines.

## SUBTASK 6: Re-export GitHub Repository Operations

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Immediately after pull request operation exports

**What to add:**

```rust
// Re-export GitHub API operations - Repositories
pub use create_branch::create_branch as create_github_branch; // Aliased to avoid conflict
pub use create_or_update_file::create_or_update_file;
pub use create_repository::create_repository;
pub use fork_repository::fork_repository;
pub use get_file_contents::get_file_contents;
pub use push_files::push_files as github_push_files; // Aliased to distinguish from git push
pub use search_repositories::search_repositories;
```

**Why:** 
- Exports all 7 repository operations to crate root
- `create_branch` aliased as `create_github_branch` to avoid future conflict with Git branch operations
- `push_files` aliased as `github_push_files` for clarity

**Verification:** `grep "pub use.*::" src/lib.rs | grep -E "branch|repository|fork|file_contents" | wc -l` shows 7 lines.

## INSERTION SUMMARY

All additions happen in [src/lib.rs](../src/lib.rs):

1. **After line 28:** Add `pub mod github;`
2. **After that:** Add 23 GitHub module declarations
3. **After line 42 (Git exports):** Add GitHub infrastructure exports
4. **After that:** Add 23 GitHub function exports

Total additions: ~30 lines

## DEFINITION OF DONE

- [ ] `pub mod github;` declared in lib.rs
- [ ] All 23 GitHub operation modules declared in lib.rs
- [ ] GitHubError and GitHubResult exported from lib.rs
- [ ] All 23 GitHub functions exported from lib.rs
- [ ] Aliases applied for create_branch and push_files
- [ ] `cargo check` passes with zero errors
- [ ] All GitHub operations compile successfully

## VERIFICATION COMMANDS

```bash
# Verify github module declared
grep "^pub mod github" src/lib.rs

# Count GitHub module declarations
grep "^pub mod.*comment\|issue\|pull_request\|repository\|fork\|file" src/lib.rs | wc -l
# Should be 23

# Verify GitHub infrastructure exports
grep "pub use github::" src/lib.rs

# Count GitHub function exports
grep "pub use.*::" src/lib.rs | grep -v "^pub use add\|branch\|checkout\|clone\|commit\|fetch\|log\|merge\|open" | wc -l
# Should be 25+ (23 operations + 2 infrastructure)

# Verify aliases
grep "create_github_branch" src/lib.rs
grep "github_push_files" src/lib.rs

# Final compilation check
cargo check 2>&1 | grep "Finished"
# Should show: Finished dev [unoptimized + debuginfo]

# Verify no errors
cargo check 2>&1 | grep "error\[E" | wc -l
# Should be 0
```

## SUCCESS VERIFICATION

After completion, test that GitHub operations are accessible:

```rust
// This should compile:
use gitgix::{create_issue, add_issue_comment, GitHubError};
```

## CONSTRAINTS

- **NO TESTS:** Do not write unit tests for GitHub operations
- **NO BENCHMARKS:** Do not write benchmarks for GitHub operations
- **FOCUS:** Only modify src/lib.rs to add declarations and exports

## NOTES

- This task depends on GHAPI_1 (EmitterBuilder) and GHAPI_2 (github module)
- After this task, all GitHub functionality is fully operational
- The 23 GitHub operation files already exist with complete implementations
- Aliases prevent naming conflicts with existing/future Git operations
- Organization by category (Issues/PRs/Repos) mirrors GitHub API structure
- All GitHub operations follow the same async pattern as Git operations

## REFERENCE: GITHUB OPERATION FILES

All these files already exist in `src/` with complete implementations:

**Issues (7):**
- add_issue_comment.rs
- create_issue.rs
- get_issue.rs
- get_issue_comments.rs
- list_issues.rs
- search_issues.rs
- update_issue.rs

**Pull Requests (9):**
- add_pull_request_review_comment.rs
- create_pull_request.rs
- create_pull_request_review.rs
- get_pull_request_comments.rs
- get_pull_request_files.rs
- get_pull_request_reviews.rs
- get_pull_request_status.rs
- request_copilot_review.rs
- update_pull_request.rs

**Repositories (7):**
- create_branch.rs (GitHub API version)
- create_or_update_file.rs
- create_repository.rs
- fork_repository.rs
- get_file_contents.rs
- push_files.rs
- search_repositories.rs