# Task 03: Trait-Based Service Layer

## Core Objective

Add `GitGixService` trait abstraction for testability, mockability, and clean architecture while maintaining 100% backward compatibility with existing free-function API.

## Why Traits?

**Benefits:**
1. **Testability** - Mock implementations for unit tests without filesystem I/O
2. **Swappable backends** - Could add libgit2 implementation alongside gix
3. **Compile-time polymorphism** - Zero runtime cost with static dispatch
4. **Clean separation** - Interface vs implementation, following SOLID principles
5. **Future extensibility** - Easy to add new implementations (e.g., remote Git service, in-memory testing backend)

## Current State Analysis

### Verified Existing Architecture

**Current implementation ([src/lib.rs:1-268](../src/lib.rs)):**
- **Free functions** exported from individual modules
- **PathBuf-based RepoHandle** (lines 112-220) that reopens repository on every operation
- **No trait abstraction** - all operations are concrete implementations
- **AsyncTask/AsyncStream primitives** already implemented ✅

**Module structure verified:**

```
src/lib.rs          - Core types, error handling, module exports (268 lines)
src/async_task.rs   - AsyncTask/AsyncStream implementations (148 lines) ✅
src/clone.rs        - clone_repo() function (126 lines)
src/open.rs         - open_repo(), discover_repo(), init functions (326 lines)
src/add.rs          - add() function with staging
src/branch.rs       - branch() function
src/checkout.rs     - checkout() function
src/commit.rs       - commit() function with Signature type (267 lines)
src/fetch.rs        - fetch() function
src/log.rs          - log() function returning AsyncStream (244 lines)
src/merge.rs        - merge() function with MergeOutcome type
```

**Draft files (for reference only):**
```
src/a.rs            - Draft trait definition (lines 348-400)
src/b.rs            - Draft runtime implementation (lines 121-468)
src/c.rs            - Draft option struct consolidation (lines 163-246)
src/d.rs            - Additional draft implementations
```

**IMPORTANT:** Draft files are reference implementations only. The actual task uses existing operation modules, not draft files.

### Verified Type Definitions

All required types already exist in the codebase:

**From [src/lib.rs](../src/lib.rs):**
```rust
// Line 110: Core result type
pub type GitResult<T> = Result<T, GitError>;

// Line 112-220: Repository handle
pub struct RepoHandle {
    path: PathBuf,
}

// Line 222: Commit identifier
pub type CommitId = ObjectId;

// Line 226-231: Commit info for streaming
pub struct CommitInfo {
    pub id: CommitId,
    pub author: Signature,
    pub summary: String,
    pub time: DateTime<Utc>,
}
```

**From [src/commit.rs:13-17](../src/commit.rs#L13):**
```rust
/// Git signature (author/committer) information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub time: DateTime<Utc>,
}
```

**From [src/merge.rs:11-17](../src/merge.rs#L11):**
```rust
/// Outcome of a merge operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// Fast-forward with resulting commit ID.
    FastForward(CommitId),
    /// New merge commit created, returning its ID.
    MergeCommit(CommitId),
    /// Already up to date – no changes required.
    AlreadyUpToDate,
}
```

All types are already exported from lib.rs and ready to use.

### Verified Free Function Signatures

**From [src/clone.rs:56](../src/clone.rs#L56):**
```rust
/// Execute clone operation with the given options.
pub fn clone_repo(opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
    AsyncTask::spawn(move || {
        // ... implementation
    })
}
```

**From [src/open.rs:12](../src/open.rs#L12):**
```rust
/// Open an existing repository at the given path.
pub fn open_repo<P: AsRef<Path>>(path: P) -> AsyncTask<GitResult<RepoHandle>> {
    let path = path.as_ref().to_path_buf();
    AsyncTask::spawn(move || {
        // ... implementation
    })
}
```

**From [src/commit.rs:106](../src/commit.rs#L106):**
```rust
/// Execute commit operation with the given options.
pub fn commit(repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
    AsyncTask::spawn(move || {
        // ... implementation
    })
}
```

**From [src/log.rs:65](../src/log.rs#L65):**
```rust
/// Execute log operation with the given options, returning a stream of commits.
pub fn log(repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::task::spawn_blocking(move || {
        // ... implementation streams results to tx
    });
    AsyncStream::new(rx)
}
```

**Pattern confirmed:** All free functions use AsyncTask/AsyncStream, all return GitResult<T>, all use option structs with builder pattern.

### Verified Option Structs

All option structs exist in their respective modules with builder patterns:

- `CloneOpts` in [src/clone.rs:16-52](../src/clone.rs#L16)
- `CheckoutOpts` in [src/checkout.rs:11-27](../src/checkout.rs#L11)
- `AddOpts` in src/add.rs
- `CommitOpts` in [src/commit.rs:19-103](../src/commit.rs#L19)
- `BranchOpts` in src/branch.rs
- `FetchOpts` in src/fetch.rs
- `MergeOpts` in [src/merge.rs:22-50](../src/merge.rs#L22)
- `LogOpts` in [src/log.rs:11-63](../src/log.rs#L11)

All are already exported from lib.rs (lines 31-42).

## Implementation Strategy

### Phase 1: Add Trait Definition to lib.rs

**Location:** Insert after CommitInfo struct definition (after line 231 in [src/lib.rs](../src/lib.rs))

**Full trait implementation:**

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

**Why these trait bounds:**
- `Send` - Can be moved across threads (required for tokio::spawn)
- `Sync` - Can be shared across threads (allows Arc<dyn GitGixService>)
- `'static` - No borrowed data (required for spawning tasks)

**Why this method signature pattern:**
- `&self` - Immutable, stateless service (no internal state)
- All state managed through RepoHandle parameter
- Consistent return types: AsyncTask<GitResult<T>> or AsyncStream<GitResult<T>>

### Phase 2: Create Runtime Implementation Module

**Create new file:** `src/runtime.rs` (85 lines total)

This module provides the default production implementation by delegating to existing free functions:

```rust
//! GitGixRuntime - concrete implementation of GitGixService.
//!
//! This is the default, production-ready implementation that uses the gix
//! library for all Git operations.

use std::path::PathBuf;

use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts, CommitId, CommitInfo,
    CommitOpts, FetchOpts, GitGixService, GitResult, LogOpts, MergeOpts, MergeOutcome,
    RepoHandle,
};

/// Production runtime implementing all Git operations via gix.
///
/// This is a zero-sized type (no fields) that implements [`GitGixService`].
/// All state is managed through [`RepoHandle`] which is passed to operations.
///
/// # Example
///
/// ```rust
/// use gitgix::*;
///
/// let runtime = GitGixRuntime::new();
/// let task = runtime.clone_repo(CloneOpts::new("url", "/path"));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    /// Create a new runtime instance.
    ///
    /// Since GitGixRuntime is zero-sized, this is essentially free.
    #[inline]
    pub fn new() -> Self {
        Self
    }
}

impl GitGixService for GitGixRuntime {
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        // Delegate to existing free function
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

**Why simple delegation:**
- Zero risk - uses existing tested implementations
- Task 03 can be completed independently
- Task 04 will optimize implementations later
- Maintains backward compatibility perfectly

**Why zero-sized struct:**
- No runtime overhead
- Clone/Copy are essentially no-ops
- Can be used in static contexts
- Default implementation is free

### Phase 3: Update lib.rs Module Declaration and Exports

**Location 1:** Add module declaration after async_task (around line 14):

```rust
// Async task module
pub mod async_task;

// Runtime implementation
pub mod runtime;
```

**Location 2:** Add runtime export in re-export section (around line 42):

```rust
// Re-export all operation functions
pub use add::{add, AddOpts};
pub use branch::{branch, BranchOpts};
// ... existing exports ...

// Re-export trait and runtime
pub use runtime::GitGixRuntime;

// Note: GitGixService trait is defined in lib.rs itself, so it's
// automatically available in the crate root namespace
```

### Phase 4: Verify Backward Compatibility

**CRITICAL:** All existing code must continue to work unchanged:

**Existing free function API (unchanged):**
```rust
use gitgix::*;

// This continues to work exactly as before
let repo = clone_repo(CloneOpts::new("url", "/path")).await??;
add(repo.clone(), AddOpts::new(["file.txt"])).await??;
let commit_id = commit(repo, CommitOpts::message("Update")).await??;
```

**New trait-based API (additional option):**
```rust
use gitgix::*;

// New alternative using trait
let service = GitGixRuntime::new();
let repo = service.clone_repo(CloneOpts::new("url", "/path")).await??;
service.add(repo.clone(), AddOpts::new(["file.txt"])).await??;
let commit_id = service.commit(repo, CommitOpts::message("Update")).await??;
```

**Both APIs work:** Free functions and trait methods coexist perfectly.

## Detailed File Changes

### File 1: src/lib.rs

**Changes required:**

1. **After line 14:** Add runtime module declaration
   ```rust
   pub mod runtime;
   ```

2. **After line 231 (after CommitInfo struct):** Add complete trait definition (~120 lines)

3. **Around line 42 (in re-exports):** Add runtime export
   ```rust
   pub use runtime::GitGixRuntime;
   ```

**Total lines added:** ~123 lines

### File 2: src/runtime.rs (NEW FILE)

**Create complete new file with:**
- Module documentation
- Use statements for all required types
- GitGixRuntime struct definition
- GitGixService trait implementation with delegation

**Total lines:** ~85 lines

### File 3: No changes to operation modules

**IMPORTANT:** All existing operation modules (clone.rs, commit.rs, etc.) remain completely unchanged. No modifications needed.

### File 4: Cargo.toml

**No changes required.** All dependencies already present:
- tokio with "sync" feature ✅
- futures for Stream trait ✅
- gix ✅
- chrono ✅
- thiserror ✅

## Integration with Task Dependencies

### Task 01 (Async Task Refactor) - COMPLETE ✅

Verified from [src/async_task.rs](../src/async_task.rs):
- ✅ AsyncTask<T> implemented (lines 15-61)
- ✅ AsyncStream<T> implemented (lines 82-148)
- ✅ spawn() and spawn_async() methods work correctly
- ✅ Future and Stream traits properly implemented
- ✅ oneshot and mpsc channels used internally

**No blockers** - Task 01 provides exactly what we need.

### Task 02 (Arc RepoHandle) - NOT BLOCKING

Current RepoHandle uses PathBuf (line 114 in lib.rs), but this doesn't block Task 03:
- Trait can be defined with current RepoHandle ✅
- Runtime implementation works with current RepoHandle ✅
- Task 02 will optimize RepoHandle later (transparent to trait users) ✅

**No blockers** - Task 03 proceeds independently.

## API Usage Examples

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
use tokio::sync::oneshot;

// Mock implementation for testing
struct MockGitService;

impl GitGixService for MockGitService {
    fn clone_repo(&self, _opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        // Return test fixture instead of real clone
        let (tx, rx) = oneshot::channel();
        tokio::task::spawn(async move {
            let _ = tx.send(Ok(create_test_repo_handle()));
        });
        AsyncTask::new(rx)
    }

    fn commit(&self, _repo: RepoHandle, _opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
        // Return fake commit ID
        let (tx, rx) = oneshot::channel();
        tokio::task::spawn(async move {
            let _ = tx.send(Ok(create_test_commit_id()));
        });
        AsyncTask::new(rx)
    }

    // ... implement other methods with test fixtures
    fn open_repo(&self, _path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
        unimplemented!("Not needed for this test")
    }
    
    fn fetch(&self, _repo: RepoHandle, _opts: FetchOpts) -> AsyncTask<GitResult<()>> {
        unimplemented!()
    }
    
    fn checkout(&self, _repo: RepoHandle, _opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
        unimplemented!()
    }
    
    fn add(&self, _repo: RepoHandle, _opts: AddOpts) -> AsyncTask<GitResult<()>> {
        unimplemented!()
    }
    
    fn branch(&self, _repo: RepoHandle, _opts: BranchOpts) -> AsyncTask<GitResult<()>> {
        unimplemented!()
    }
    
    fn merge(&self, _repo: RepoHandle, _opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> {
        unimplemented!()
    }
    
    fn log(&self, _repo: RepoHandle, _opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
        let (_, rx) = tokio::sync::mpsc::unbounded_channel();
        AsyncStream::new(rx)
    }
}

// Helper functions for test fixtures
fn create_test_repo_handle() -> RepoHandle {
    // Create a test RepoHandle (implementation depends on your test setup)
    RepoHandle::from_path("/tmp/test-repo")
}

fn create_test_commit_id() -> CommitId {
    // Create a test commit ID
    use gix::hash::ObjectId;
    ObjectId::empty_tree(gix::hash::Kind::Sha1)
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
    let commit_id = service.commit(repo, CommitOpts::message("test")).await??;
    println!("Commit: {}", commit_id);
    Ok(())
}
```

### Example 5: Trait Object in Struct

```rust
use gitgix::*;

struct GitWorkflow {
    service: Box<dyn GitGixService>,
}

impl GitWorkflow {
    fn new(service: impl GitGixService + 'static) -> Self {
        Self {
            service: Box::new(service),
        }
    }

    async fn run(&self, repo_url: &str, path: &str) -> Result<CommitId, Box<dyn std::error::Error>> {
        let repo = self.service.clone_repo(CloneOpts::new(repo_url, path)).await??;
        let commit_id = self.service.commit(repo, CommitOpts::message("Initial")).await??;
        Ok(commit_id)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let workflow = GitWorkflow::new(GitGixRuntime::new());
    let commit_id = workflow.run("url", "/tmp/repo").await?;
    println!("Created commit: {}", commit_id);
    Ok(())
}
```

## Implementation Checklist

### Step 1: Add Trait to lib.rs
- [ ] Insert trait definition after line 231 (after CommitInfo struct)
- [ ] Verify trait has all 9 methods with correct signatures
- [ ] Verify trait bounds: `Send + Sync + 'static`
- [ ] Verify documentation is complete

### Step 2: Create runtime.rs
- [ ] Create new file `src/runtime.rs`
- [ ] Add module documentation
- [ ] Add all use statements
- [ ] Define GitGixRuntime struct (zero-sized, derive Debug, Clone, Copy, Default)
- [ ] Implement `new()` constructor
- [ ] Implement GitGixService trait with 9 delegating methods

### Step 3: Update lib.rs Exports
- [ ] Add `pub mod runtime;` after line 14
- [ ] Add `pub use runtime::GitGixRuntime;` around line 42
- [ ] Verify no conflicts with existing exports

### Step 4: Verify Compilation
- [ ] Run `cargo check` - should pass without errors
- [ ] Run `cargo build` - should compile successfully
- [ ] Verify no warnings about unused code

### Step 5: Verify API Works
- [ ] Test trait-based API compiles: `GitGixRuntime::new()`
- [ ] Test free functions still work (backward compatibility)
- [ ] Verify trait object creation: `Box<dyn GitGixService>`

## Definition of Done

### Core Requirements

✅ **Trait Definition:**
- Trait `GitGixService` defined in lib.rs after line 231
- All 9 methods present with correct signatures
- Trait bounds: `Send + Sync + 'static`
- Complete rustdoc documentation

✅ **Runtime Implementation:**
- File `src/runtime.rs` created
- `GitGixRuntime` struct defined (zero-sized)
- All 9 trait methods implemented via delegation
- Module properly documented

✅ **Exports:**
- `pub mod runtime;` added to lib.rs
- `pub use runtime::GitGixRuntime;` added to lib.rs
- No conflicts with existing exports

✅ **Compilation:**
- `cargo check` passes without errors
- `cargo build` completes successfully
- No warnings (except existing ones)

✅ **Backward Compatibility:**
- All existing free functions still work
- Existing code compiles without changes
- No breaking changes to public API

✅ **API Functionality:**
- Can create `GitGixRuntime::new()`
- Can call trait methods
- Can create `Box<dyn GitGixService>`
- Free functions and trait methods coexist

### Verification Commands

```bash
# Navigate to project
cd /Volumes/samsung_t9/projects/y/gitgix

# Verify compilation
cargo check

# Build project
cargo build

# Check that exports work
cargo doc --no-deps
```

### Success Criteria

1. **Compiles without errors** - cargo check passes
2. **Trait is accessible** - `use gitgix::GitGixService;` works
3. **Runtime is accessible** - `use gitgix::GitGixRuntime;` works
4. **Backward compatible** - Existing code unchanged
5. **Delegation works** - Runtime methods call free functions

## Next Steps (Task 04)

After completing Task 03, Task 04 will:
1. Implement optimized runtime methods (no delegation)
2. Use Arc-based RepoHandle from Task 02
3. Implement all option fields (no ignoring with `_`)
4. Add proper error handling throughout
5. Add performance optimizations
6. Consider adding helper methods to RepoHandle

## Summary

**What this task accomplishes:**
- ✅ Adds `GitGixService` trait abstraction (~120 lines)
- ✅ Creates `GitGixRuntime` implementation (~85 lines)
- ✅ Maintains 100% backward compatibility
- ✅ Enables testability with mocks
- ✅ Sets foundation for Task 04
- ✅ Zero risk via delegation pattern

**What this task does NOT do:**
- ❌ Optimize runtime implementation (that's Task 04)
- ❌ Change RepoHandle to Arc (that's Task 02)
- ❌ Remove draft files (that's Task 05)
- ❌ Change operation modules (they stay as-is)

**Task scope:**
- **Complexity:** Low
- **Time estimate:** 2-3 hours
- **Lines of code:** ~208 lines total (123 in lib.rs + 85 in runtime.rs)
- **Risk:** Minimal (delegation ensures correctness)

**Files modified:**
1. `src/lib.rs` - Add trait definition, module declaration, exports (~123 lines added)
2. `src/runtime.rs` - New file with runtime struct and trait impl (~85 lines)

**Files unchanged:**
- All operation modules (clone.rs, commit.rs, etc.)
- Cargo.toml
- All existing functionality

## Reference Files

### Gitoxide Source (Not Needed for This Task)
No external dependencies or library research required. All types and functions already exist in the codebase.

### Project Source Files (Verified)

**Core files:**
- [src/lib.rs:1-268](../src/lib.rs) - Current implementation
- [src/async_task.rs:1-148](../src/async_task.rs) - AsyncTask/AsyncStream ✅

**Operation modules:**
- [src/clone.rs:56](../src/clone.rs#L56) - clone_repo function
- [src/open.rs:12](../src/open.rs#L12) - open_repo function
- [src/commit.rs:13-17](../src/commit.rs#L13) - Signature type
- [src/commit.rs:106](../src/commit.rs#L106) - commit function
- [src/merge.rs:11-17](../src/merge.rs#L11) - MergeOutcome type
- [src/log.rs:65](../src/log.rs#L65) - log function

**Draft files (reference only):**
- [src/a.rs:348-400](../src/a.rs#L348) - Draft trait definition
- [src/b.rs:121-468](../src/b.rs#L121) - Draft runtime implementation
- [src/c.rs:163-246](../src/c.rs#L163) - Draft option structs

## Implementation Pattern Summary

**Before (free functions only):**
```rust
// Only option: free functions
let repo = clone_repo(opts).await??;
commit(repo, opts).await??;
```

**After (two options):**
```rust
// Option 1: Free functions (unchanged)
let repo = clone_repo(opts).await??;
commit(repo, opts).await??;

// Option 2: Trait-based API (new)
let service = GitGixRuntime::new();
let repo = service.clone_repo(opts).await??;
service.commit(repo, opts).await??;
```

Both APIs coexist perfectly. The trait adds testability and extensibility without breaking existing code.
