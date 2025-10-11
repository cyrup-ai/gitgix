# Task 03: Trait-Based Service Layer

## Core Objective

Add `GitGixService` trait abstraction for testability, mockability, and clean architecture while maintaining backward compatibility with existing free-function API.

## Why Traits?

**Benefits:**
1. **Testability** - Mock implementations for unit tests without filesystem I/O
2. **Swappable backends** - Could add libgit2 implementation alongside gix
3. **Compile-time polymorphism** - Zero runtime cost with static dispatch
4. **Clean separation** - Interface vs implementation, following SOLID principles
5. **Future extensibility** - Easy to add new implementations (e.g., remote Git service, in-memory testing backend)

## Current State Analysis

### Existing Architecture (src/lib.rs:1-267)

The current implementation uses:
- **Free functions** like `clone_repo()`, `commit()`, `fetch()`, etc. in separate module files
- **PathBuf-based RepoHandle** (lines 112-220) that reopens repository on every operation
- **No trait abstraction** - all operations are concrete implementations
- **AsyncTask/AsyncStream primitives** already implemented (Task 01 complete)

**Files with operations:**
- [`src/clone.rs`](../src/clone.rs) - Clone operation (95 lines)
- [`src/open.rs`](../src/open.rs) - Open, init, discover operations
- [`src/add.rs`](../src/add.rs) - Staging files
- [`src/branch.rs`](../src/branch.rs) - Branch management
- [`src/checkout.rs`](../src/checkout.rs) - Checkout operation
- [`src/commit.rs`](../src/commit.rs) - Commit creation (272 lines)
- [`src/fetch.rs`](../src/fetch.rs) - Network fetch
- [`src/log.rs`](../src/log.rs) - History streaming
- [`src/merge.rs`](../src/merge.rs) - Merge operations

### Target Architecture (from src/a.rs:348-400)

The draft implementation in `src/a.rs` shows the ideal trait design:

```rust
/// Async, channel-based service mirroring common Git CLI verbs.
///
/// All methods return immediately with AsyncTask/AsyncStream handles.
/// Runtime failures are carried in the task's Result.
pub trait GitGixService: Send + Sync + 'static {
    // Repository lifecycle
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>>;
    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>>;

    // Network
    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>>;

    // Working tree
    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>>;
    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>>;
    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>;

    // Branching
    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>>;

    // Merging
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;

    // History
    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}
```

**Key trait characteristics (from [src/a.rs:358](../src/a.rs#L358)):**
- `Send + Sync + 'static` bounds for tokio compatibility
- All methods take `&self` (immutable) - stateless service pattern
- Return types use `AsyncTask<GitResult<T>>` for consistent error handling
- Streaming operation (`log`) uses `AsyncStream<GitResult<CommitInfo>>`

## Implementation Strategy

### Phase 1: Add Trait Definition to lib.rs

**Location:** `src/lib.rs` after type definitions (after line 232)

**Add trait with complete documentation:**

```rust
// ============================================================================
// GitGixService Trait - Service abstraction for all Git operations
// ============================================================================

/// Async, channel-based Git service mirroring common CLI verbs.
///
/// All methods return immediately with [`AsyncTask`] or [`AsyncStream`] handles.
/// Runtime failures are carried in the task's [`Result`], making call-site
/// usage infallible.
///
/// # Design Principles
///
/// - **Stateless**: All methods take `&self`, allowing concurrent operations
/// - **Async-first**: Returns channel-based primitives for zero-blocking I/O
/// - **Testable**: Easy to mock for unit tests without filesystem access
/// - **Extensible**: Can implement alternative backends (libgit2, remote service, etc.)
///
/// # Example
///
/// ```rust
/// use gitgix::*;
///
/// #[tokio::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let service = GitGixRuntime::new();
///
///     // Clone a repository
///     let task = service.clone_repo(CloneOpts::new("url", "/path"));
///     let handle = task.await??;
///
///     // Make a commit
///     let task = service.commit(handle, CommitOpts::message("Initial commit"));
///     let commit_id = task.await??;
///
///     Ok(())
/// }
/// ```
pub trait GitGixService: Send + Sync + 'static {
    // -------------------------------------------------------------------------
    // Repository lifecycle
    // -------------------------------------------------------------------------

    /// Clone a remote repository into the destination path.
    ///
    /// Returns an async task that resolves to a [`RepoHandle`] on success.
    /// The repository must not exist at the destination path.
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>>;

    /// Open an existing repository at the given path.
    ///
    /// Returns an async task that resolves to a [`RepoHandle`] on success.
    /// The path must point to a valid Git repository.
    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>>;

    // -------------------------------------------------------------------------
    // Network operations
    // -------------------------------------------------------------------------

    /// Fetch updates from a remote repository.
    ///
    /// Downloads objects and refs from the remote without modifying the
    /// working tree.
    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>>;

    // -------------------------------------------------------------------------
    // Working tree operations
    // -------------------------------------------------------------------------

    /// Checkout a branch, tag, or commit.
    ///
    /// Updates HEAD and the working tree to match the specified reference.
    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>>;

    /// Stage file changes to the index (git add).
    ///
    /// Adds the specified paths to the staging area for the next commit.
    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>>;

    /// Create a new commit from staged changes.
    ///
    /// Returns the object ID of the newly created commit.
    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>;

    // -------------------------------------------------------------------------
    // Branch management
    // -------------------------------------------------------------------------

    /// Create, delete, or list branches.
    ///
    /// The specific operation depends on the options provided.
    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>>;

    // -------------------------------------------------------------------------
    // Merge operations
    // -------------------------------------------------------------------------

    /// Merge another branch into the current branch.
    ///
    /// Returns the merge outcome (fast-forward, merge commit, or already up-to-date).
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;

    // -------------------------------------------------------------------------
    // History and inspection
    // -------------------------------------------------------------------------

    /// Stream commit history with optional filters.
    ///
    /// Returns a stream of commit information that can be consumed incrementally.
    /// The stream ends when history is exhausted or filters are satisfied.
    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}
```

**Critical details:**
- Place trait AFTER all type definitions (RepoHandle, CommitInfo, error types, option structs)
- Place BEFORE any impl blocks
- Include comprehensive rustdoc with examples
- All trait bounds must be `Send + Sync + 'static` for tokio spawning

### Phase 2: Create Runtime Implementation Module

**Create new file:** `src/runtime.rs`

This will be a minimal stub for now (Task 04 will complete it). For Task 03, we only need the structure:

```rust
//! GitGixRuntime - concrete implementation of GitGixService.
//!
//! This is the default, production-ready implementation that uses the gix
//! library for all Git operations.

use std::path::PathBuf;

use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts, CommitId, CommitInfo,
    CommitOpts, FetchOpts, GitError, GitGixService, GitResult, LogOpts, MergeOpts, MergeOutcome,
    RepoHandle,
};

/// Production runtime implementing all Git operations via gix.
///
/// This is a zero-sized type (no fields) that implements [`GitGixService`].
/// All state is managed through [`RepoHandle`] which is passed to operations.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    /// Create a new runtime instance.
    #[inline]
    pub fn new() -> Self {
        Self
    }
}

impl GitGixService for GitGixRuntime {
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        // Delegate to existing free function for now
        crate::clone::clone_repo(opts)
    }

    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
        crate::open::open_repo(path)
    }

    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
        crate::fetch::fetch(repo, opts)
    }

    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
        crate::checkout::checkout(repo, opts)
    }

    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>> {
        crate::add::add(repo, opts)
    }

    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
        crate::commit::commit(repo, opts)
    }

    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
        crate::branch::branch(repo, opts)
    }

    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> {
        crate::merge::merge(repo, opts)
    }

    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
        crate::log::log(repo, opts)
    }
}
```

**Why this simple delegation approach:**
- Allows Task 03 to be completed independently of Task 04
- Existing free functions already have correct implementations
- Task 04 will optimize the runtime implementation
- Zero risk of breaking existing functionality

### Phase 3: Keep Backward-Compatible Free Functions

**Location:** `src/lib.rs` after trait definition

Add convenience functions that delegate to a default runtime:

```rust
// ============================================================================
// Free functions - backward-compatible ergonomic API
// ============================================================================

/// Create a default runtime instance for free function delegation.
#[inline]
fn default_runtime() -> GitGixRuntime {
    GitGixRuntime::new()
}

// Note: Keep all existing free function exports in place!
// They now delegate to GitGixRuntime methods internally, but users
// don't see this - the API remains unchanged.
//
// The existing free functions in clone.rs, commit.rs, etc. already work.
// This section is just documenting the pattern for new functions.
```

**IMPORTANT:** The existing free functions in their respective modules (clone.rs, commit.rs, etc.) should remain unchanged. They already have the correct signatures and implementations. We're just adding the trait as an alternative API.

### Phase 4: Update lib.rs Module Declaration and Exports

**Location:** `src/lib.rs` near top (after async_task module)

Add runtime module:
```rust
// Runtime implementation
pub mod runtime;
```

**Location:** `src/lib.rs` in the re-export section (around line 30-42)

Add trait and runtime exports:
```rust
// Re-export trait and runtime
pub use runtime::GitGixRuntime;

// Note: GitGixService trait is automatically available in the crate root
// since it's defined directly in lib.rs
```

## Detailed File Changes

### File 1: src/lib.rs

**Changes required:**

1. **After line 232 (after CommitInfo struct):** Add complete trait definition (see Phase 1)
2. **After trait definition:** Add free function helper (see Phase 3)
3. **After line 14 (module declarations):** Add `pub mod runtime;`
4. **In re-exports section (around line 31-42):** Add `pub use runtime::GitGixRuntime;`

**Lines to add:** ~150 lines total
- Trait definition: ~120 lines (with documentation)
- Free function helper: ~5 lines
- Module/export: ~2 lines

### File 2: src/runtime.rs (NEW FILE)

Create entire new file with:
- Module documentation
- GitGixRuntime struct definition
- GitGixService trait implementation (delegation)

**Total lines:** ~85 lines

### File 3: Cargo.toml

**No changes required** - all dependencies already present:
- `tokio` with "sync" feature ✓
- `futures` for Stream trait ✓
- `gix` ✓
- All other dependencies ✓

## Integration with Task Dependencies

### Task 01 (Async Task Refactor) - COMPLETE

Evidence from [`src/async_task.rs`](../src/async_task.rs):
- ✅ `AsyncTask<T>` uses `oneshot::Receiver<T>` internally (line 19)
- ✅ `AsyncStream<T>` uses `mpsc::UnboundedReceiver<T>` internally (line 82)
- ✅ Both implement proper Future/Stream traits
- ✅ `spawn()` and `spawn_async()` methods work correctly

**No issues** - Task 01 provides exactly what we need.

### Task 02 (Arc RepoHandle) - NOT YET COMPLETE

Current RepoHandle (from [`src/lib.rs:112-220`](../src/lib.rs#L112)):
- Uses `PathBuf` storage (line 114)
- `raw()` returns `Result<gix::Repository, GitError>` (line 134)
- Reopens repo on every call

**Impact on Task 03:**
- Trait can still be defined with current RepoHandle
- Runtime implementation works with current RepoHandle
- Task 02 will optimize RepoHandle internals later (transparent to trait users)

**No blocking issues** - Task 03 can proceed.

## Reference Implementations from Draft Files

### From src/a.rs (Trait Design Pattern)

Key learnings:
- **Trait bounds** (line 358): `Send + Sync + 'static` are essential for tokio
- **Return types** (lines 362-399): Always use `AsyncTask<GitResult<T>>` pattern
- **Streaming** (line 399): Use `AsyncStream<GitResult<T>>` for multi-result operations
- **Helper methods** (lines 412-433): `resolve()` and `branch_head()` should be on RepoHandle

### From src/b.rs (Runtime Implementation Pattern)

Key learnings from [`src/b.rs:121-468`](../src/b.rs#L121):
- **Spawn pattern** (lines 32-42): Use `spawn_task()` helper with oneshot channel
- **Stream pattern** (lines 44-57): Use `spawn_stream()` helper with mpsc channel
- **Error handling** (throughout): Always use `?` for error propagation, never unwrap/expect
- **Silent progress** (lines 63-78): Use custom progress handler for performance

**For Task 03:** We use simple delegation instead of reimplementing. Task 04 will handle full implementation.

## API Examples

### Example 1: Using Trait-Based API

```rust
use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create service instance
    let service = GitGixRuntime::new();

    // Clone repository
    let clone_task = service.clone_repo(
        CloneOpts::new("https://github.com/user/repo.git", "/tmp/repo")
            .branch("main")
            .shallow(1)
    );
    let repo = clone_task.await??;

    // Stage files
    let add_task = service.add(repo.clone(), AddOpts::new(["README.md"]));
    add_task.await??;

    // Commit
    let commit_task = service.commit(
        repo.clone(),
        CommitOpts::message("Update README")
    );
    let commit_id = commit_task.await??;

    println!("Created commit: {}", commit_id);
    Ok(())
}
```

### Example 2: Using Free Function API (Backward Compatible)

```rust
use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use free functions - exactly as before!
    let repo = clone_repo(
        CloneOpts::new("https://github.com/user/repo.git", "/tmp/repo")
    ).await??;

    add(repo.clone(), AddOpts::new(["README.md"])).await??;

    let commit_id = commit(
        repo.clone(),
        CommitOpts::message("Update README")
    ).await??;

    println!("Created commit: {}", commit_id);
    Ok(())
}
```

### Example 3: Mock for Testing

```rust
use gitgix::*;

// Mock implementation for testing
struct MockGitService;

impl GitGixService for MockGitService {
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        AsyncTask::spawn_async(async {
            // Return test fixture instead of real clone
            Ok(create_test_repo())
        })
    }

    fn commit(&self, _repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
        AsyncTask::spawn_async(async {
            // Return fake commit ID
            Ok(create_test_commit_id())
        })
    }

    // ... implement other methods with test fixtures
}

#[tokio::test]
async fn test_my_git_workflow() {
    let service = MockGitService;

    // Test without touching filesystem!
    let repo = service.clone_repo(CloneOpts::new("url", "/tmp")).await.unwrap().unwrap();
    let commit_id = service.commit(repo, CommitOpts::message("test")).await.unwrap().unwrap();

    assert!(commit_id.to_string().len() > 0);
}
```

### Example 4: Dynamic Dispatch with Box<dyn Trait>

```rust
use gitgix::*;

fn get_service(use_mock: bool) -> Box<dyn GitGixService> {
    if use_mock {
        Box::new(MockGitService)
    } else {
        Box::new(GitGixRuntime::new())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = get_service(false);
    let repo = service.clone_repo(CloneOpts::new("url", "/path")).await??;
    // ... use repo
    Ok(())
}
```

## Definition of Done

### Code Compiles Successfully

```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```
**Expected:** No errors, all warnings acceptable

### Trait is Properly Defined

Verify in `src/lib.rs`:
- ✅ Trait definition exists after type definitions
- ✅ All 9 methods are present with correct signatures
- ✅ Trait has `Send + Sync + 'static` bounds
- ✅ Complete rustdoc documentation

### Runtime Module Compiles

```bash
cargo check --lib
```
**Expected:** Runtime module compiles without errors

### Backward Compatibility Maintained

All existing code continues to work:
- ✅ Free functions still available
- ✅ Existing module structure intact
- ✅ No breaking changes to public API

### Exports are Correct

From Rust code:
```rust
use gitgix::*;

// Should compile without errors:
let runtime: GitGixRuntime = GitGixRuntime::new();
let _service: &dyn GitGixService = &runtime;
```

### Documentation is Complete

```bash
cargo doc --no-deps --open
```
**Expected:** Trait and runtime documentation renders correctly

## Next Steps (Task 04)

After completing Task 03, proceed to Task 04 which will:
1. Implement optimized runtime methods (no delegation)
2. Use Arc-based RepoHandle from Task 02
3. Add proper error handling throughout
4. Implement all option fields (no ignoring with `_`)
5. Add performance optimizations

## Summary

**What this task accomplishes:**
- ✅ Adds `GitGixService` trait abstraction
- ✅ Creates `GitGixRuntime` stub implementation
- ✅ Maintains 100% backward compatibility
- ✅ Enables testability with mocks
- ✅ Sets foundation for Task 04

**What this task does NOT do:**
- ❌ Optimize runtime implementation (that's Task 04)
- ❌ Change RepoHandle to Arc (that's Task 02)
- ❌ Remove draft files (that's Task 05)
- ❌ Add comprehensive tests (that's Task 06)

**Task scope:** Low complexity, 2-3 hours, ~235 lines of code across 2 files.

**Files modified:**
1. `src/lib.rs` - Add trait definition, module declaration, exports (~150 lines added)
2. `src/runtime.rs` - New file with runtime struct and delegation (~85 lines)

**Files unchanged:**
- All operation modules (clone.rs, commit.rs, etc.) remain as-is
- Cargo.toml unchanged
- All existing tests continue to work
