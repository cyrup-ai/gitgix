# Task 05: Integration & Cleanup

## Core Objective

Integrate the new `runtime.rs` module into `lib.rs`, establish backward-compatible API delegation, and remove obsolete draft files while preserving all GitHub-related functionality and existing examples.

## Context: Current State Analysis

### Existing Module Structure (from src/lib.rs)

**Current Git operation modules (lines 20-28):**
- [`src/add.rs`](../src/add.rs) - 181 lines
- [`src/branch.rs`](../src/branch.rs) - 210 lines
- [`src/checkout.rs`](../src/checkout.rs) - 116 lines
- [`src/clone.rs`](../src/clone.rs) - 125 lines
- [`src/commit.rs`](../src/commit.rs) - 277 lines
- [`src/fetch.rs`](../src/fetch.rs) - 123 lines
- [`src/log.rs`](../src/log.rs) - 212 lines
- [`src/merge.rs`](../src/merge.rs) - 312 lines
- [`src/open.rs`](../src/open.rs) - 319 lines

**Total:** 1,875 lines of working Git operation code

**Current re-exports (lines 31-42):**
```rust
pub use add::{add, AddOpts};
pub use branch::{branch, BranchOpts};
pub use checkout::{checkout, CheckoutOpts};
pub use clone::{clone_repo, CloneOpts};
pub use commit::{commit, CommitOpts, Signature};
pub use fetch::{fetch, FetchOpts};
pub use log::{log, LogOpts};
pub use merge::{merge, MergeOpts, MergeOutcome};
pub use open::{
    discover_repo, init_bare_repo, init_repo, is_repository, open_repo, probe_repository,
    RepositoryInfo,
};
```

### Non-Git Files (DO NOT TOUCH)

**GitHub integration files** (separate functionality, keep as-is):
- src/add_issue_comment.rs
- src/add_pull_request_review_comment.rs
- src/common.rs
- src/create_branch.rs
- src/create_issue.rs
- src/create_or_update_file.rs
- src/create_pull_request.rs
- src/create_pull_request_review.rs
- src/create_repository.rs
- src/fork_repository.rs
- src/get_file_contents.rs
- src/get_issue.rs
- src/get_issue_comments.rs
- src/get_pull_request_comments.rs
- src/get_pull_request_files.rs
- src/get_pull_request_reviews.rs
- src/get_pull_request_status.rs
- src/list_issues.rs
- src/push_files.rs
- src/request_copilot_review.rs
- src/search.rs
- src/search_issues.rs
- src/search_repositories.rs
- src/update_issue.rs
- src/update_pull_request.rs

**Important:** These files reference a different GitHub API architecture (octocrab). They are NOT part of the Git operation refactor.

### Draft Files to Remove

**After Task 04 completes:**
- [`src/a.rs`](../src/a.rs) - 463 lines (trait definitions, merged into lib.rs)
- [`src/b.rs`](../src/b.rs) - 468 lines (runtime implementation, merged into runtime.rs)
- [`src/c.rs`](../src/c.rs) - 287 lines (alternate implementation, not used)
- [`src/d.rs`](../src/d.rs) - 468 lines (duplicate of b.rs, not used)

**Total to remove:** 1,686 lines of draft code

### Examples (Need to Verify)

**Current example:** [`examples/test_api.rs`](../examples/test_api.rs)
- Tests basic gix API directly (not gitgix wrapper)
- No changes needed (doesn't use gitgix operations)

## Implementation Strategy

### Decision: Keep Individual Operation Modules

**IMPORTANT CHANGE FROM ORIGINAL PLAN:**

**DO NOT delete individual operation modules** (add.rs, branch.rs, etc.) for these reasons:

1. **Documentation value** - Each module has comprehensive rustdoc examples and builder pattern documentation
2. **Modularity** - Clean separation makes codebase more maintainable
3. **Reference implementation** - Useful for understanding implementation details
4. **Git history** - Preserves evolution of each operation
5. **Low cost** - No harm in keeping well-structured code

**Instead:**
- Keep operation modules as-is
- runtime.rs will import and delegate to these modules (or re-implement)
- lib.rs continues to re-export from operation modules
- Zero breaking changes for existing users

### Integration Approach: Add Runtime Alongside

**Strategy:** Add runtime module and trait without disrupting existing code.

**Result:** Users can choose:
1. **Free function API** (existing, unchanged)
2. **Trait-based API** (new, via runtime)

## Detailed Implementation Plan

### Phase 1: Add Runtime Module to lib.rs

**File:** `src/lib.rs`

**Location:** After line 28 (after `pub mod open;`)

**Add:**
```rust
// Runtime implementation
pub mod runtime;
```

**Location:** After line 17 (after AsyncTask re-export)

**Add trait and runtime re-exports:**
```rust
// Re-export runtime and service trait
pub use runtime::GitGixRuntime;

// Note: GitGixService trait will be defined in lib.rs (Task 03)
// so it's automatically available at crate root
```

**Result:** lib.rs will have:
```rust
// Line 14
pub mod async_task;

// Line 17
pub use crate::async_task::{AsyncStream, AsyncTask};
pub use runtime::GitGixRuntime;

// Lines 20-29
pub mod add;
pub mod branch;
pub mod checkout;
pub mod clone;
pub mod commit;
pub mod fetch;
pub mod log;
pub mod merge;
pub mod open;
pub mod runtime;  // NEW

// Lines 31-42 (unchanged)
pub use add::{add, AddOpts};
// ... rest of re-exports
```

### Phase 2: Verify Backward Compatibility

**No changes needed to lib.rs re-exports!**

The existing re-exports (lines 31-42) continue to work because:
1. Operation modules still exist
2. Free functions still exported from modules
3. runtime.rs is additive, not replacing

**API remains:**
```rust
// Still works (from operation modules)
use gitgix::*;
let task = clone_repo(CloneOpts::new("url", "/path"));
```

**New API available:**
```rust
// Also works (from runtime)
use gitgix::*;
let runtime = GitGixRuntime::new();
let task = runtime.clone_repo(CloneOpts::new("url", "/path"));
```

### Phase 3: Remove Draft Files

**Delete immediately** (these are drafts, not production code):

```bash
cd /Volumes/samsung_t9/projects/y/gitgix
rm src/a.rs
rm src/b.rs
rm src/c.rs
rm src/d.rs
```

**Verification after deletion:**
```bash
cargo check
```

**Expected:** No errors (these files are not referenced in lib.rs)

### Phase 4: Verify Examples Work

**File:** [`examples/test_api.rs`](../examples/test_api.rs)

**Current state:** Tests raw gix API, not gitgix wrapper

**Action:** No changes needed

**Verification:**
```bash
cargo run --example test_api
```

**Expected:** Runs without errors

**Optional: Add trait-based example** (create new file):

**File:** `examples/trait_usage.rs` (NEW)

```rust
//! Example showing trait-based API usage

use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create runtime instance
    let runtime = GitGixRuntime::new();

    // Clone a repository using trait method
    let clone_task = runtime.clone_repo(
        CloneOpts::new("https://github.com/rust-lang/rust", "/tmp/rust-repo")
            .shallow(1)
    );

    println!("Cloning repository...");
    match clone_task.await {
        Ok(Ok(handle)) => {
            println!("✓ Repository cloned successfully!");
            println!("  Path: {:?}", handle.path());
        }
        Ok(Err(e)) => eprintln!("✗ Clone failed: {}", e),
        Err(e) => eprintln!("✗ Task error: {}", e),
    }

    Ok(())
}
```

### Phase 5: Update Module Documentation

**File:** `src/lib.rs` (lines 1-5)

**Current:**
```rust
//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.
```

**Update to:**
```rust
//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate.
//!
//! ## Architecture
//!
//! - **Modular design**: Each Git operation in its own module with builder patterns
//! - **Async-first**: All operations return `AsyncTask` or `AsyncStream` for true async/await
//! - **Trait-based**: `GitGixService` trait enables testing and mocking
//! - **Zero-copy**: Repository handles use Arc internally for efficient sharing
//! - **Type-safe**: Comprehensive error types with From implementations
//!
//! ## Usage
//!
//! ### Free Function API (Simple)
//!
//! ```rust,no_run
//! use gitgix::*;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let repo = clone_repo(CloneOpts::new("url", "/path")).await??;
//!     add(repo.clone(), AddOpts::new(["file.txt"])).await??;
//!     let commit_id = commit(repo, CommitOpts::message("Initial commit")).await??;
//!     Ok(())
//! }
//! ```
//!
//! ### Trait-Based API (Testable)
//!
//! ```rust,no_run
//! use gitgix::*;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let runtime = GitGixRuntime::new();
//!     let repo = runtime.clone_repo(CloneOpts::new("url", "/path")).await??;
//!     runtime.add(repo.clone(), AddOpts::new(["file.txt"])).await??;
//!     let commit_id = runtime.commit(repo, CommitOpts::message("Initial commit")).await??;
//!     Ok(())
//! }
//! ```
//!
//! ### Mocking for Tests
//!
//! ```rust,no_run
//! use gitgix::*;
//!
//! struct MockGit;
//!
//! impl GitGixService for MockGit {
//!     fn clone_repo(&self, _opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
//!         AsyncTask::spawn_async(async { Ok(create_test_repo()) })
//!     }
//!     // ... implement other methods
//! }
//! ```
```

## Files Modified Summary

### Modified Files

**1. src/lib.rs**
- Add `pub mod runtime;` (1 line at line ~29)
- Add `pub use runtime::GitGixRuntime;` (1 line at line ~18)
- Update module documentation (lines 1-5 → ~60 lines with examples)

**Total changes to lib.rs:** ~60 lines added, ~5 lines replaced

### Deleted Files

**Draft files only:**
- src/a.rs (463 lines) ✗
- src/b.rs (468 lines) ✗
- src/c.rs (287 lines) ✗
- src/d.rs (468 lines) ✗

**Total deleted:** 1,686 lines

### Preserved Files (Unchanged)

**Git operation modules:**
- src/add.rs ✓
- src/branch.rs ✓
- src/checkout.rs ✓
- src/clone.rs ✓
- src/commit.rs ✓
- src/fetch.rs ✓
- src/log.rs ✓
- src/merge.rs ✓
- src/open.rs ✓

**Supporting modules:**
- src/async_task.rs ✓

**GitHub integration (all 24 files):**
- src/add_issue_comment.rs ✓
- src/common.rs ✓
- (... and 22 others) ✓

### New Files (Optional)

**examples/trait_usage.rs** - Example showing trait-based API (~35 lines)

## Definition of Done

### Code Compiles Successfully

```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```
**Expected:** No errors

### No Warnings

```bash
cargo clippy -- -D warnings
```
**Expected:** Zero warnings

### Module Structure Verified

```bash
ls -la src/{a,b,c,d}.rs 2>&1 | grep "No such file"
```
**Expected:** All 4 draft files report "No such file or directory"

```bash
ls -la src/runtime.rs
```
**Expected:** File exists

### API Exports Verified

```bash
cargo doc --no-deps
```
**Expected:** Documentation builds without errors

**Check exports:**
- `gitgix::GitGixRuntime` is documented ✓
- `gitgix::GitGixService` is documented ✓
- All free functions still available ✓

### Examples Run

```bash
cargo run --example test_api
```
**Expected:** Runs successfully (unchanged example)

```bash
cargo run --example trait_usage
```
**Expected:** Runs successfully (if created)

### Backward Compatibility Maintained

**Test that old code still works:**

```rust
use gitgix::*;

#[tokio::main]
async fn main() {
    // This should still compile and work
    let task = clone_repo(CloneOpts::new("url", "/path"));
    let handle = task.await.unwrap().unwrap();
}
```

**Expected:** Compiles without errors

## Integration Checklist

**Before starting:**
- [ ] Task 01 (AsyncTask) complete
- [ ] Task 02 (Arc RepoHandle) complete
- [ ] Task 03 (Trait definition) complete
- [ ] Task 04 (Runtime implementation) complete

**Phase 1 - Add Runtime Module:**
- [ ] Add `pub mod runtime;` to lib.rs line ~29
- [ ] Add `pub use runtime::GitGixRuntime;` to lib.rs line ~18
- [ ] Run `cargo check` - should pass

**Phase 2 - Verify Backward Compatibility:**
- [ ] Verify all existing re-exports unchanged (lines 31-42)
- [ ] Run `cargo build` - should pass
- [ ] Test that free functions still work

**Phase 3 - Remove Draft Files:**
- [ ] Delete src/a.rs
- [ ] Delete src/b.rs
- [ ] Delete src/c.rs
- [ ] Delete src/d.rs
- [ ] Run `cargo check` - should still pass

**Phase 4 - Verify Examples:**
- [ ] Run `cargo run --example test_api` - should work
- [ ] Optionally create trait_usage.rs example
- [ ] Run `cargo test --examples` if tests exist

**Phase 5 - Update Documentation:**
- [ ] Update lib.rs module documentation (lines 1-5)
- [ ] Add usage examples to module docs
- [ ] Run `cargo doc --no-deps` - should build cleanly

**Final Verification:**
- [ ] `cargo check` passes
- [ ] `cargo clippy` passes with no warnings
- [ ] `cargo doc` builds without errors
- [ ] All examples run successfully
- [ ] No dead code warnings

## Rollback Plan

If issues are discovered during integration:

**Safety net:**
```bash
# Before deleting draft files, create backup branch
git checkout -b backup-pre-integration
git add src/{a,b,c,d}.rs
git commit -m "Backup draft files before deletion"
git checkout main
```

**Rollback steps if needed:**
1. Revert lib.rs changes: `git checkout HEAD -- src/lib.rs`
2. Restore draft files: `git checkout backup-pre-integration -- src/{a,b,c,d}.rs`
3. Remove runtime.rs if problematic: `rm src/runtime.rs`
4. Run `cargo check` to verify rollback

## Dependencies

**Required (must be complete):**
- ✅ Task 01: AsyncTask/AsyncStream with channels
- ✅ Task 02: Arc-based RepoHandle
- ✅ Task 03: GitGixService trait definition
- ✅ Task 04: runtime.rs implementation

**Blocks:**
- Task 06: Verification and testing (depends on this integration)

## Estimated Complexity

**Low-Medium** - Mostly additive changes with mechanical deletions.

**Time estimate:** 1-2 hours

**Risk level:** Low
- Additive changes (runtime module)
- Deletions are safe (draft files not referenced)
- Backward compatibility fully preserved
- Easy rollback if needed

## Success Criteria

**Code quality:**
- ✅ cargo check passes
- ✅ cargo clippy passes with zero warnings
- ✅ cargo doc builds without errors

**File structure:**
- ✅ src/runtime.rs exists and is referenced in lib.rs
- ✅ src/a.rs deleted
- ✅ src/b.rs deleted
- ✅ src/c.rs deleted
- ✅ src/d.rs deleted
- ✅ All operation modules preserved (add.rs, branch.rs, etc.)
- ✅ All GitHub integration files preserved

**API compatibility:**
- ✅ Existing free function API unchanged
- ✅ New trait-based API available
- ✅ All existing code continues to work
- ✅ Examples run successfully

**Documentation:**
- ✅ Module documentation updated with examples
- ✅ Both API styles documented
- ✅ Rustdoc builds cleanly

## Summary

**What Task 05 accomplishes:**
- ✅ Integrates runtime.rs into lib.rs
- ✅ Maintains 100% backward compatibility
- ✅ Removes obsolete draft files (a.rs, b.rs, c.rs, d.rs)
- ✅ Preserves all working code (operation modules, GitHub integration)
- ✅ Updates documentation with usage examples

**What Task 05 does NOT do:**
- ❌ Delete operation modules (they remain as documentation/reference)
- ❌ Change GitHub integration files
- ❌ Modify examples (unless creating new trait example)
- ❌ Add extensive tests (that's Task 06)
- ❌ Change any existing API signatures

**Scope:** Clean, surgical integration with minimal changes and zero risk.

**Key principle:** Additive changes only. No breaking changes. Easy rollback if needed.
