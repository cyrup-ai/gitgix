# Task 05: Integration & Cleanup

## Core Objective

Integrate the new `runtime.rs` module into `lib.rs`, establish backward-compatible API delegation, and remove obsolete draft files (a.rs, b.rs, c.rs, d.rs ONLY) while preserving ALL operational code including Git operations, GitHub API operations, and existing examples.

## Prerequisites - What Must Exist Before Starting

**This task assumes Tasks 01-04 are COMPLETE:**

✅ **Task 01 (AsyncTask):** [src/async_task.rs](../src/async_task.rs) exists with:
- `AsyncTask<T>` using oneshot channels
- `AsyncStream<T>` using mpsc unbounded channels
- Both implement Future/Stream traits

✅ **Task 02 (Arc RepoHandle):** [src/lib.rs:113-190](../src/lib.rs#L113) has:
- `RepoHandle` with `inner: Arc<gix::Repository>`
- `raw() -> &gix::Repository` method (no Result)
- Marked as `unsafe impl Send`

✅ **Task 03 (Trait Definition):** [src/lib.rs](../src/lib.rs) contains:
- `pub trait GitGixService` with all 9 methods
- Trait bounds: `Send + Sync + 'static`
- Method signatures using AsyncTask/AsyncStream

✅ **Task 04 (Runtime Implementation):** [src/runtime.rs](../src/runtime.rs) exists with:
- `pub struct GitGixRuntime` (zero-sized)
- `impl GitGixService for GitGixRuntime` with all 9 methods
- Complete implementations (not just delegation)

**If any prerequisite is missing, complete that task first before proceeding with Task 05.**

## Verified Current State

### Current lib.rs Structure

**Verified from [src/lib.rs:1-243](../src/lib.rs):**

**Lines 1-5:** Module documentation
```rust
//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.
```

**Lines 14-17:** Async task module
```rust
// Async task module
pub mod async_task;

// Re-export async task types
pub use crate::async_task::{AsyncStream, AsyncTask};
```

**Lines 20-28:** Git operation modules
```rust
// Import all operation modules
pub mod add;
pub mod branch;
pub mod checkout;
pub mod clone;
pub mod commit;
pub mod fetch;
pub mod log;
pub mod merge;
pub mod open;
```

**Lines 31-42:** Re-exports
```rust
// Re-export all operation functions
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

**Lines 113-190:** RepoHandle (Arc-based, Task 02 complete)
```rust
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

unsafe impl Send for RepoHandle {}
```

### Verified Files in src/

**Git operation modules (KEEP):**
- [src/add.rs](../src/add.rs) - 182 lines ✓
- [src/branch.rs](../src/branch.rs) - 195 lines ✓
- [src/checkout.rs](../src/checkout.rs) - 103 lines ✓
- [src/clone.rs](../src/clone.rs) - 126 lines ✓
- [src/commit.rs](../src/commit.rs) - 267 lines ✓
- [src/fetch.rs](../src/fetch.rs) - 126 lines ✓
- [src/log.rs](../src/log.rs) - 244 lines ✓
- [src/merge.rs](../src/merge.rs) - 313 lines ✓
- [src/open.rs](../src/open.rs) - 326 lines ✓

**Total:** ~1,880 lines of working Git operation code

**Draft files to remove (DELETE):**
- [src/a.rs](../src/a.rs) - 464 lines ✗
- [src/b.rs](../src/b.rs) - 469 lines ✗
- [src/c.rs](../src/c.rs) - 287 lines ✗
- [src/d.rs](../src/d.rs) - 469 lines ✗

**Total to delete:** ~1,689 lines

**GitHub API operation files (KEEP - CORE FUNCTIONALITY):**
- src/add_issue_comment.rs ✓
- src/add_pull_request_review_comment.rs ✓
- src/common.rs ✓ (contains test helpers)
- src/create_branch.rs ✓
- src/create_issue.rs ✓
- src/create_or_update_file.rs ✓
- src/create_pull_request.rs ✓
- src/create_pull_request_review.rs ✓
- src/create_repository.rs ✓
- src/fork_repository.rs ✓
- src/get_file_contents.rs ✓
- src/get_issue.rs ✓
- src/get_issue_comments.rs ✓
- src/get_pull_request_comments.rs ✓
- src/get_pull_request_files.rs ✓
- src/get_pull_request_reviews.rs ✓
- src/get_pull_request_status.rs ✓
- src/list_issues.rs ✓
- src/push_files.rs ✓
- src/request_copilot_review.rs ✓
- src/search.rs ✓
- src/search_issues.rs ✓
- src/search_repositories.rs ✓
- src/update_issue.rs ✓
- src/update_pull_request.rs ✓

**IMPORTANT:** These files implement GitHub REST API operations using `octocrab`. They are CORE FUNCTIONALITY alongside Git operations. See Task 07 for implementing the missing GitHub module infrastructure to make these operational.

### Verified Examples

**Current:** [examples/test_api.rs](../examples/test_api.rs) (208 lines)
- Tests raw gix API directly
- Does NOT use gitgix wrapper functions
- No changes needed for Task 05

## Implementation Strategy

### Decision: Keep Individual Operation Modules

**IMPORTANT:** Do NOT delete operation modules (add.rs, branch.rs, etc.)

**Reasons:**
1. **Documentation value** - Comprehensive rustdoc and examples
2. **Modularity** - Clean code organization
3. **Reference implementation** - Useful for understanding
4. **Backward compatibility** - Existing code continues to work
5. **Low cost** - No harm in keeping well-structured code

**Result:**
- Operation modules remain unchanged
- runtime.rs provides alternative trait-based API
- lib.rs continues to re-export from operation modules
- Zero breaking changes

### Integration Approach

**Strategy:** Add runtime module alongside existing code.

**Two APIs coexist:**
1. **Free function API** (existing, unchanged)
2. **Trait-based API** (new, via runtime)

## Detailed Implementation Plan

### Phase 1: Add Runtime Module Declaration

**File:** [src/lib.rs](../src/lib.rs)

**Location:** After line 28 (after `pub mod open;`)

**Before:**
```rust
pub mod add;
pub mod branch;
pub mod checkout;
pub mod clone;
pub mod commit;
pub mod fetch;
pub mod log;
pub mod merge;
pub mod open;

// Re-export all operation functions
```

**After:**
```rust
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

// Re-export all operation functions
```

**Change:** Add 1 line at line 29

### Phase 2: Add Runtime Re-export

**File:** [src/lib.rs](../src/lib.rs)

**Location:** After line 17 (after AsyncTask re-export)

**Before:**
```rust
// Async task module
pub mod async_task;

// Re-export async task types
pub use crate::async_task::{AsyncStream, AsyncTask};

// Import all operation modules
```

**After:**
```rust
// Async task module
pub mod async_task;

// Re-export async task types
pub use crate::async_task::{AsyncStream, AsyncTask};

// Re-export runtime
pub use runtime::GitGixRuntime;

// Import all operation modules
```

**Change:** Add 3 lines at line 18-20

**Note:** GitGixService trait is already in lib.rs (from Task 03), so it's automatically available at crate root.

### Phase 3: Verify Backward Compatibility

**No changes to existing re-exports (lines 31-42)!**

The existing re-exports continue to work:
```rust
pub use add::{add, AddOpts};
pub use branch::{branch, BranchOpts};
// ... etc
```

**Why it works:**
- Operation modules still exist
- Free functions still exported
- runtime.rs is additive only

**Old code still works:**
```rust
use gitgix::*;
let task = clone_repo(CloneOpts::new("url", "/path"));
```

**New code also works:**
```rust
use gitgix::*;
let runtime = GitGixRuntime::new();
let task = runtime.clone_repo(CloneOpts::new("url", "/path"));
```

### Phase 4: Remove Draft Files

**Delete these files (NOT referenced anywhere):**

```bash
cd /Volumes/samsung_t9/projects/y/gitgix
rm src/a.rs
rm src/b.rs
rm src/c.rs
rm src/d.rs
```

**Verification:**
```bash
cargo check
```

**Expected:** No errors (draft files are not imported in lib.rs)

### Phase 5: Update Module Documentation

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Lines 1-5

**Current:**
```rust
//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.
```

**Replace with:**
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
//!     let commit_id = commit(repo, CommitOpts::message("Initial")).await??;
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
//!     let commit_id = runtime.commit(repo, CommitOpts::message("Initial")).await??;
//!     Ok(())
//! }
//! ```
//!
//! ### Mocking for Tests
//!
//! ```rust,no_run
//! use gitgix::*;
//! use tokio::sync::oneshot;
//!
//! struct MockGit;
//!
//! impl GitGixService for MockGit {
//!     fn clone_repo(&self, _opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
//!         let (tx, rx) = oneshot::channel();
//!         tokio::spawn(async move {
//!             let _ = tx.send(Ok(create_test_repo()));
//!         });
//!         AsyncTask::new(rx)
//!     }
//!     // ... implement other methods
//!     # fn open_repo(&self, _: std::path::PathBuf) -> AsyncTask<GitResult<RepoHandle>> { unimplemented!() }
//!     # fn fetch(&self, _: RepoHandle, _: FetchOpts) -> AsyncTask<GitResult<()>> { unimplemented!() }
//!     # fn checkout(&self, _: RepoHandle, _: CheckoutOpts) -> AsyncTask<GitResult<()>> { unimplemented!() }
//!     # fn add(&self, _: RepoHandle, _: AddOpts) -> AsyncTask<GitResult<()>> { unimplemented!() }
//!     # fn commit(&self, _: RepoHandle, _: CommitOpts) -> AsyncTask<GitResult<CommitId>> { unimplemented!() }
//!     # fn branch(&self, _: RepoHandle, _: BranchOpts) -> AsyncTask<GitResult<()>> { unimplemented!() }
//!     # fn merge(&self, _: RepoHandle, _: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> { unimplemented!() }
//!     # fn log(&self, _: RepoHandle, _: LogOpts) -> AsyncStream<GitResult<CommitInfo>> { 
//!     #     let (_, rx) = tokio::sync::mpsc::unbounded_channel();
//!     #     AsyncStream::new(rx)
//!     # }
//! }
//! # fn create_test_repo() -> RepoHandle { unimplemented!() }
//! ```
```

**Change:** Replace 5 lines with ~75 lines (adds usage examples)

## Files Modified Summary

### Modified Files

**[src/lib.rs](../src/lib.rs):**
1. Line 18-20: Add runtime re-export (3 lines)
2. Line 29: Add runtime module declaration (1 line)
3. Lines 1-5: Update module documentation (replace 5 lines with ~75 lines)

**Total changes:** ~74 lines added

### Deleted Files

**Draft files only (NOT referenced in lib.rs):**
- src/a.rs (464 lines) ✗
- src/b.rs (469 lines) ✗
- src/c.rs (287 lines) ✗
- src/d.rs (469 lines) ✗

**Total deleted:** ~1,689 lines

### Preserved Files (NO changes)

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
- src/async_task.rs ✓

**GitHub integration (all 24 files):** ✓

**Examples:**
- examples/test_api.rs ✓

### Expected New Files (from Task 04)

**[src/runtime.rs](../src/runtime.rs):** Created in Task 04
- Contains `GitGixRuntime` struct
- Implements `GitGixService` trait
- ~700-900 lines

## Implementation Checklist

### Prerequisites Verification
- [ ] Verify Task 01 complete: `AsyncTask` and `AsyncStream` exist in src/async_task.rs
- [ ] Verify Task 02 complete: `RepoHandle` has `inner: Arc<gix::Repository>`
- [ ] Verify Task 03 complete: `GitGixService` trait defined in src/lib.rs
- [ ] Verify Task 04 complete: src/runtime.rs exists with full implementation

### Phase 1: Add Runtime Module
- [ ] Open src/lib.rs
- [ ] At line 18-20: Add `pub use runtime::GitGixRuntime;`
- [ ] At line 29: Add `pub mod runtime;`
- [ ] Save file
- [ ] Run `cargo check` - should pass

### Phase 2: Verify Backward Compatibility
- [ ] Verify lines 31-42 unchanged (existing re-exports)
- [ ] Run `cargo build` - should pass
- [ ] Test old API compiles: `clone_repo(CloneOpts::new("url", "/path"))`
- [ ] Test new API compiles: `GitGixRuntime::new().clone_repo(...)`

### Phase 3: Remove Draft Files
- [ ] Run: `rm src/a.rs`
- [ ] Run: `rm src/b.rs`
- [ ] Run: `rm src/c.rs`
- [ ] Run: `rm src/d.rs`
- [ ] Verify deleted: `ls src/{a,b,c,d}.rs` should fail
- [ ] Run `cargo check` - should still pass

### Phase 4: Update Documentation
- [ ] Replace src/lib.rs lines 1-5 with expanded documentation
- [ ] Include both API usage examples
- [ ] Include mocking example
- [ ] Save file
- [ ] Run `cargo doc --no-deps` - should build cleanly

### Final Verification
- [ ] `cargo check` passes
- [ ] `cargo build` passes
- [ ] `cargo doc --no-deps` builds without errors
- [ ] Draft files deleted
- [ ] Runtime module integrated
- [ ] Backward compatibility maintained

## Definition of Done

### Core Requirements

✅ **Runtime Integration:**
- `pub mod runtime;` added to lib.rs (line 29)
- `pub use runtime::GitGixRuntime;` added to lib.rs (line 18-20)
- Compilation succeeds

✅ **Draft Files Removed:**
- src/a.rs deleted
- src/b.rs deleted
- src/c.rs deleted
- src/d.rs deleted
- `ls src/{a,b,c,d}.rs` returns "No such file or directory"

✅ **Documentation Updated:**
- Module documentation (lib.rs lines 1-~75) includes:
  - Architecture overview
  - Free function API example
  - Trait-based API example
  - Mocking example
- All examples use `no_run` to avoid compilation during doc build

✅ **Backward Compatibility:**
- Existing re-exports unchanged (lib.rs lines 31-42)
- Free function API still works
- No breaking changes
- Old code compiles without modifications

✅ **Compilation:**
```bash
cargo check
```
Expected: Success with zero errors

```bash
cargo build
```
Expected: Success with zero errors

✅ **Documentation:**
```bash
cargo doc --no-deps
```
Expected: Builds cleanly, no errors

### Verification Commands

**Check runtime integration:**
```bash
grep -n "pub mod runtime" src/lib.rs
```
Expected: Line 29: `pub mod runtime;`

```bash
grep -n "pub use runtime::GitGixRuntime" src/lib.rs
```
Expected: Line 18-20: `pub use runtime::GitGixRuntime;`

**Verify draft files deleted:**
```bash
ls src/{a,b,c,d}.rs 2>&1
```
Expected: "No such file or directory" for all 4 files

**Verify compilation:**
```bash
cargo check && cargo build
```
Expected: Both succeed

**Verify documentation:**
```bash
cargo doc --no-deps 2>&1 | grep -i error
```
Expected: No output (no errors)

### Success Criteria

**Code Quality:**
- ✅ cargo check passes
- ✅ cargo build passes
- ✅ cargo doc builds without errors
- ✅ No compiler warnings

**File Structure:**
- ✅ src/runtime.rs referenced in lib.rs
- ✅ src/a.rs deleted
- ✅ src/b.rs deleted
- ✅ src/c.rs deleted
- ✅ src/d.rs deleted
- ✅ All operation modules preserved
- ✅ All GitHub integration files preserved

**API Compatibility:**
- ✅ Existing free function API unchanged
- ✅ New trait-based API available via `GitGixRuntime`
- ✅ Both APIs documented with examples
- ✅ Existing code continues to work

## Integration with Dependencies

### Task 01 (Async Task) - COMPLETE ✅

Verified from [src/async_task.rs:1-148](../src/async_task.rs):
- `AsyncTask<T>` implemented
- `AsyncStream<T>` implemented
- Both work correctly with runtime

### Task 02 (Arc RepoHandle) - COMPLETE ✅

Verified from [src/lib.rs:113-190](../src/lib.rs#L113):
- RepoHandle has `inner: Arc<gix::Repository>`
- `raw() -> &gix::Repository` (no Result)
- Marked as `Send`

### Task 03 (Trait Definition) - REQUIRED

**Must be complete before Task 05:**
- GitGixService trait must be defined in lib.rs
- All 9 methods must be specified
- Trait bounds: `Send + Sync + 'static`

### Task 04 (Runtime Implementation) - REQUIRED

**Must be complete before Task 05:**
- src/runtime.rs must exist
- GitGixRuntime struct must be defined
- All 9 trait methods must be implemented

### Task 06 (Verification) - NEXT

**Task 05 must be complete before Task 06:**
- Task 06 depends on integrated runtime
- Will verify both APIs work correctly
- Will add examples if needed

## Rollback Plan

If integration issues occur:

**Before making changes:**
```bash
git checkout -b backup-pre-integration
git add .
git commit -m "Backup before Task 05 integration"
```

**Rollback steps if needed:**
```bash
# Revert lib.rs changes
git checkout HEAD -- src/lib.rs

# Restore draft files if needed
git checkout backup-pre-integration -- src/{a,b,c,d}.rs

# Verify rollback
cargo check
```

## Estimated Complexity

**Low** - Mostly additive changes with mechanical file deletions.

**Time estimate:** 30 minutes - 1 hour

**Risk level:** Very Low
- Additive changes only (runtime integration)
- Deletions are safe (draft files not referenced)
- Backward compatibility 100% preserved
- Easy rollback

## Summary

**What Task 05 accomplishes:**
- ✅ Integrates runtime.rs into lib.rs (~4 lines of changes)
- ✅ Removes obsolete draft files (a.rs, b.rs, c.rs, d.rs)
- ✅ Updates module documentation with usage examples (~70 lines)
- ✅ Maintains 100% backward compatibility
- ✅ Preserves all working code (operation modules, GitHub integration)

**What Task 05 does NOT do:**
- ❌ Delete operation modules (they remain as reference/documentation)
- ❌ Change GitHub integration files (completely separate)
- ❌ Modify examples (test_api.rs unchanged)
- ❌ Change any existing API signatures
- ❌ Add new functionality

**Scope:** Clean, surgical integration with minimal changes and zero risk.

**Key principle:** Additive changes only. No breaking changes. Easy rollback if needed.

**Dependencies:**
- Task 01 (Async Task): Complete ✅
- Task 02 (Arc RepoHandle): Complete ✅
- Task 03 (Trait Definition): Required before starting
- Task 04 (Runtime Implementation): Required before starting

**Files created/modified:**
1. src/lib.rs - Add 4 lines for runtime integration, update documentation (~74 lines total)

**Files deleted:**
1. src/a.rs
2. src/b.rs
3. src/c.rs
4. src/d.rs

**Files unchanged:**
- All 9 operation modules (add.rs, branch.rs, etc.)
- All 24 GitHub integration files
- examples/test_api.rs
- Cargo.toml
