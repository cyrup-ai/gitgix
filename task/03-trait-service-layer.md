# Task 03: Trait-Based Service Layer

## Core Objective

Add `GitGixService` trait abstraction for testability, mockability, and clean architecture while maintaining 100% backward compatibility with existing free-function API.

## Why Traits?

**Benefits:**
1. **Testability** - Mock implementations without filesystem I/O
2. **Swappable backends** - Could add libgit2 implementation alongside gix
3. **Compile-time polymorphism** - Zero runtime cost with static dispatch
4. **Clean separation** - Interface vs implementation, following SOLID principles
5. **Future extensibility** - Easy to add new implementations (e.g., remote Git service, in-memory testing backend)

## Current State Analysis

### Verified Existing Architecture

**Current lib.rs ([src/lib.rs](../src/lib.rs) - 224 lines):**
- **Arc-based RepoHandle** (lines 124-181) ✅ Task 02 is COMPLETE
- **Free functions** exported from individual modules (add, branch, checkout, clone, commit, fetch, log, merge, open)
- **AsyncTask/AsyncStream primitives** implemented in [src/async_task.rs](../src/async_task.rs) ✅
- **No trait abstraction yet** - all operations are concrete free functions only

**Module structure:**
```
src/
├── lib.rs (224 lines) - Core types, exports, RepoHandle with Arc
├── async_task.rs - AsyncTask/AsyncStream implementations ✅
├── add.rs - add() free function
├── branch.rs - branch() free function
├── checkout.rs - checkout() free function
├── clone.rs - clone_repo() free function
├── commit.rs (265 lines) - commit() free function, Signature type
├── fetch.rs - fetch() free function
├── log.rs (235 lines) - log() free function returning AsyncStream
├── merge.rs - merge() free function, MergeOutcome type
├── open.rs - open_repo() and related free functions
├── a.rs (464 lines) - DRAFT: Complete trait definition ⚠️
├── b.rs (469 lines) - DRAFT: Complete runtime implementation ⚠️
├── c.rs - DRAFT: Alternative version
└── d.rs - DRAFT: Additional implementation
```

### Critical Discovery: Draft Implementations Already Exist

**Draft file [src/a.rs](../src/a.rs) contains:**
- Complete `GitGixService` trait definition (lines 348-400)
- All option structs (CloneOpts, FetchOpts, CheckoutOpts, AddOpts, CommitOpts, BranchOpts, MergeOpts, LogOpts)
- All domain types (RepoHandle, CommitId, MergeOutcome, CommitInfo, Signature)
- Full trait with 9 methods matching all Git operations
- Helper methods on RepoHandle (resolve, branch_head)

**Draft file [src/b.rs](../src/b.rs) contains:**
- Complete `GitGixRuntime` implementation of GitGixService trait
- Real gix API integration (NOT simple delegation)
- spawn_task and spawn_stream helper functions
- Full implementations of all 9 trait methods using latest gix 0.74 APIs
- Progress handling with SilentProgress
- Proper async execution with tokio::spawn

**Key Insight:** This is an INTEGRATION task, not a from-scratch development task. The code exists in draft files and needs to be properly integrated into the main codebase.

### Verified Type Definitions

All required types exist in **current [src/lib.rs](../src/lib.rs):**

```rust
// Line 83: Core result type
pub type GitResult<T> = Result<T, GitError>;

// Lines 124-181: Arc-based repository handle (Task 02 COMPLETE)
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

// SAFETY: gix::Repository is Send, Arc provides synchronization
unsafe impl Send for RepoHandle {}

impl RepoHandle {
    pub fn new(inner: gix::Repository) -> Self { ... }
    pub fn raw(&self) -> &gix::Repository { ... }
}

// Line 184: Commit identifier
pub type CommitId = ObjectId;

// Lines 187-193: Commit info for streaming
pub struct CommitInfo {
    pub id: CommitId,
    pub author: Signature,
    pub summary: String,
    pub time: DateTime<Utc>,
}
```

**From [src/commit.rs:13-42](../src/commit.rs#L13):**
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub time: DateTime<Utc>,
}

impl Signature {
    pub fn new<N: Into<String>, E: Into<String>>(name: N, email: E) -> Self
    pub fn with_time<N: Into<String>, E: Into<String>>(name: N, email: E, time: DateTime<Utc>) -> Self
}
```

**From [src/merge.rs](../src/merge.rs):**
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    FastForward(CommitId),
    MergeCommit(CommitId),
    AlreadyUpToDate,
}
```

All types are exported from lib.rs and ready to use.

### Verified Free Function Signatures

All operation modules follow consistent patterns:

**From [src/commit.rs:106](../src/commit.rs#L106):**
```rust
pub fn commit(repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>
```

**From [src/log.rs:65](../src/log.rs#L65):**
```rust
pub fn log(repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>
```

**Pattern:** All free functions use AsyncTask/AsyncStream, return GitResult<T>, use option structs with builder patterns.

### Task 02 Status: COMPLETE ✅

The current RepoHandle implementation uses `Arc<gix::Repository>` (line 128 in lib.rs), which means **Task 02 (Arc RepoHandle migration) is already complete**. This is NOT a blocker for Task 03.

## Implementation Strategy

### Phase 1: Adapt Trait Definition from Draft

**Source:** [src/a.rs](../src/a.rs) lines 348-400

**Target:** [src/lib.rs](../src/lib.rs) - Insert after CommitInfo struct (after line 193)

**Required adaptations:**
1. Extract the trait definition from a.rs
2. Ensure all method signatures match current option struct APIs
3. Verify trait bounds: `Send + Sync + 'static`
4. Ensure documentation is complete and accurate
5. Check that all return types use existing AsyncTask/AsyncStream

**Trait structure to integrate:**
```rust
pub trait GitGixService: Send + Sync + 'static {
    // Repository lifecycle
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>>;
    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>>;
    
    // Network operations
    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>>;
    
    // Working tree operations
    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>>;
    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>>;
    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>;
    
    // Branch management
    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>>;
    
    // Merge operations
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;
    
    // History and inspection
    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}
```

**Why these trait bounds:**
- `Send` - Can be moved across threads (required for tokio::spawn)
- `Sync` - Can be shared across threads (allows Arc<dyn GitGixService>)
- `'static` - No borrowed data (required for spawning tasks)

### Phase 2: Create Runtime Module from Draft

**Source:** [src/b.rs](../src/b.rs) - Complete implementation

**Target:** Create new file [src/runtime.rs](../src/runtime.rs)

**Required adaptations:**
1. Copy the GitGixRuntime struct and impl from b.rs
2. Update import paths to use `crate::` instead of `super::`
3. Ensure all 9 methods match the trait definition
4. Verify helper functions (spawn_task, spawn_stream) are included
5. Ensure SilentProgress handler is included
6. Check all error handling uses current GitError variants

**Runtime structure:**
```rust
//! GitGixRuntime - concrete implementation of GitGixService.

use std::path::PathBuf;
use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts,
    CommitId, CommitInfo, CommitOpts, FetchOpts, GitGixService, GitResult,
    LogOpts, MergeOpts, MergeOutcome, RepoHandle,
};

/// Production runtime implementing all Git operations via gix.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    pub fn new() -> Self { Self }
}

impl GitGixService for GitGixRuntime {
    // ... 9 method implementations from b.rs
}
```

**Note:** The b.rs implementation uses REAL gix APIs, not simple delegation. This is more complex but provides better performance and error handling.

### Phase 3: Update lib.rs Exports

**Location 1:** Add module declaration after async_task (around line 14):
```rust
// Async task module
pub mod async_task;

// Runtime implementation
pub mod runtime;
```

**Location 2:** Add runtime export in re-export section (around line 43):
```rust
// Re-export trait and runtime
pub use runtime::GitGixRuntime;

// Note: GitGixService trait defined in lib.rs itself,
// so it's automatically available in crate root namespace
```

### Phase 4: Verify Backward Compatibility

**CRITICAL:** All existing code must continue to work unchanged.

**Existing free function API (unchanged):**
```rust
use gitgix::*;

let repo = clone_repo(CloneOpts::new("url", "/path")).await??;
add(repo.clone(), AddOpts::new(["file.txt"])).await??;
let commit_id = commit(repo, CommitOpts::message("Update")).await??;
```

**New trait-based API (additional option):**
```rust
use gitgix::*;

let service = GitGixRuntime::new();
let repo = service.clone_repo(CloneOpts::new("url", "/path")).await??;
service.add(repo.clone(), AddOpts::new(["file.txt"])).await??;
let commit_id = service.commit(repo, CommitOpts::message("Update")).await??;
```

Both APIs coexist perfectly.

## Detailed File Changes

### File 1: src/lib.rs

**Changes required:**

1. **After line 14:** Add runtime module declaration
   ```rust
   pub mod runtime;
   ```

2. **After line 193 (after CommitInfo struct):** Add complete trait definition from a.rs (~100 lines)
   - Extract trait from [src/a.rs](../src/a.rs) lines 348-400
   - Adjust documentation as needed
   - Verify all method signatures match current APIs

3. **Around line 43 (in re-exports):** Add runtime export
   ```rust
   pub use runtime::GitGixRuntime;
   ```

**Estimated lines added:** ~103 lines

### File 2: src/runtime.rs (NEW FILE)

**Create complete new file by adapting [src/b.rs](../src/b.rs):**

1. Copy module documentation and helper functions
2. Copy GitGixRuntime struct definition
3. Copy GitGixService trait implementation with all 9 methods
4. Update import paths from `super::` to `crate::`
5. Ensure all types are properly imported

**Estimated total lines:** ~450 lines (adapted from b.rs)

### File 3: Operation Modules (add.rs, commit.rs, etc.)

**No changes required.** All existing operation modules remain completely unchanged. This maintains perfect backward compatibility.

### File 4: Cargo.toml

**No changes required.** All dependencies already present:
- tokio with "sync" feature ✅
- futures for Stream trait ✅
- gix ✅
- chrono ✅
- thiserror ✅

## Integration Approach

### Step-by-Step Process

**Step 1: Extract trait from draft**
1. Open [src/a.rs](../src/a.rs)
2. Locate trait definition (lines 348-400)
3. Copy trait with documentation
4. Paste into [src/lib.rs](../src/lib.rs) after line 193
5. Verify all types are available (no compilation errors)

**Step 2: Create runtime module from draft**
1. Open [src/b.rs](../src/b.rs)
2. Copy entire file content (~469 lines)
3. Create new file [src/runtime.rs](../src/runtime.rs)
4. Paste content
5. Update imports: Change `use super::` to `use crate::`
6. Add any missing imports for helper functions

**Step 3: Update lib.rs exports**
1. Add `pub mod runtime;` after line 14
2. Add `pub use runtime::GitGixRuntime;` in exports section (around line 43)

**Step 4: Compile and verify**
1. Run `cargo check` - should pass without errors
2. Run `cargo build` - should compile successfully
3. Verify exports work: Test that `use gitgix::{GitGixService, GitGixRuntime};` compiles

## API Usage Examples

### Example 1: Using Trait-Based API

```rust
use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = GitGixRuntime::new();

    // Clone repository
    let repo = service.clone_repo(
        CloneOpts::new("https://github.com/user/repo.git", "/tmp/repo")
            .branch("main")
            .shallow(1)
    ).await??;

    // Stage files
    service.add(repo.clone(), AddOpts::new(["README.md"])).await??;

    // Commit
    let commit_id = service.commit(
        repo.clone(),
        CommitOpts::message("Update README")
    ).await??;

    println!("Created commit: {}", commit_id);
    Ok(())
}
```

### Example 2: Using Free Function API (Backward Compatible)

```rust
use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Free functions work exactly as before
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

### Example 3: Dynamic Dispatch with Box<dyn Trait>

```rust
use gitgix::*;

fn get_service(prod: bool) -> Box<dyn GitGixService> {
    if prod {
        Box::new(GitGixRuntime::new())
    } else {
        Box::new(MockGitService) // Custom mock implementation
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = get_service(true);
    let repo = service.clone_repo(CloneOpts::new("url", "/path")).await??;
    let commit_id = service.commit(repo, CommitOpts::message("test")).await??;
    println!("Commit: {}", commit_id);
    Ok(())
}
```

### Example 4: Trait Object in Struct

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

    async fn run(&self, repo_url: &str, path: &str) 
        -> Result<CommitId, Box<dyn std::error::Error>> 
    {
        let repo = self.service.clone_repo(
            CloneOpts::new(repo_url, path)
        ).await??;
        
        let commit_id = self.service.commit(
            repo, 
            CommitOpts::message("Initial")
        ).await??;
        
        Ok(commit_id)
    }
}
```

## Implementation Checklist

### Core Integration Steps

- [ ] Extract trait definition from [src/a.rs](../src/a.rs) lines 348-400
- [ ] Insert trait into [src/lib.rs](../src/lib.rs) after line 193
- [ ] Verify trait has all 9 methods with correct signatures
- [ ] Verify trait bounds: `Send + Sync + 'static`

- [ ] Copy [src/b.rs](../src/b.rs) to create [src/runtime.rs](../src/runtime.rs)
- [ ] Update imports in runtime.rs: `super::` → `crate::`
- [ ] Verify GitGixRuntime struct has Default, Debug, Clone, Copy derives
- [ ] Verify all 9 trait methods are implemented

- [ ] Add `pub mod runtime;` to lib.rs after line 14
- [ ] Add `pub use runtime::GitGixRuntime;` to lib.rs exports (around line 43)
- [ ] Verify no import conflicts

### Compilation Verification

- [ ] Run `cargo check` - passes without errors
- [ ] Run `cargo build` - compiles successfully
- [ ] Verify trait is accessible: `use gitgix::GitGixService;` works
- [ ] Verify runtime is accessible: `use gitgix::GitGixRuntime;` works
- [ ] Verify trait object creation: `Box<dyn GitGixService>` compiles

### API Functionality

- [ ] Can create `GitGixRuntime::new()`
- [ ] Can call trait methods (e.g., `service.clone_repo(...)`)
- [ ] Free functions still work (backward compatibility)
- [ ] Both APIs coexist without conflicts

## Definition of Done

### Core Requirements

✅ **Trait Definition:**
- Trait `GitGixService` defined in lib.rs after line 193
- All 9 methods present with correct signatures
- Trait bounds: `Send + Sync + 'static`
- Complete rustdoc documentation

✅ **Runtime Implementation:**
- File `src/runtime.rs` created (adapted from b.rs)
- `GitGixRuntime` struct defined
- All 9 trait methods implemented
- Module properly documented

✅ **Exports:**
- `pub mod runtime;` added to lib.rs
- `pub use runtime::GitGixRuntime;` added to lib.rs
- No conflicts with existing exports

✅ **Compilation:**
- `cargo check` passes without errors
- `cargo build` completes successfully
- No new warnings introduced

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

# Generate documentation
cargo doc --no-deps
```

### Success Criteria

1. **Compiles without errors** - cargo check passes
2. **Trait is accessible** - `use gitgix::GitGixService;` works
3. **Runtime is accessible** - `use gitgix::GitGixRuntime;` works
4. **Backward compatible** - Existing code unchanged
5. **APIs coexist** - Both free functions and trait methods available

## Next Steps (Task 04)

After completing Task 03, Task 04 may:
1. Optimize runtime implementations if needed
2. Add additional helper methods to RepoHandle
3. Enhance error handling
4. Add performance optimizations

## Summary

**What this task accomplishes:**
- ✅ Adds `GitGixService` trait abstraction (~100 lines to lib.rs)
- ✅ Creates `GitGixRuntime` implementation (~450 lines in runtime.rs)
- ✅ Maintains 100% backward compatibility
- ✅ Enables testability with mocks
- ✅ Sets foundation for future enhancements
- ✅ Uses existing draft implementations (integration, not from-scratch)

**What this task does NOT do:**
- ❌ Change existing operation modules
- ❌ Require new dependencies
- ❌ Break backward compatibility
- ❌ Require extensive new code (drafts already exist)

**Task scope:**
- **Complexity:** Low-Medium (integration task, not new development)
- **Time estimate:** 2-4 hours
- **Lines of code:** ~553 lines total (103 in lib.rs + 450 in runtime.rs)
- **Risk:** Minimal (code exists in drafts, just needs integration)

**Files modified:**
1. [src/lib.rs](../src/lib.rs) - Add trait definition, module declaration, exports (~103 lines added)
2. [src/runtime.rs](../src/runtime.rs) - NEW FILE adapted from b.rs (~450 lines)

**Files unchanged:**
- All operation modules (add.rs, branch.rs, checkout.rs, clone.rs, commit.rs, fetch.rs, log.rs, merge.rs, open.rs)
- Cargo.toml
- async_task.rs
- All existing functionality

**Draft files (reference sources):**
- [src/a.rs](../src/a.rs) - Source for trait definition
- [src/b.rs](../src/b.rs) - Source for runtime implementation
- [src/c.rs](../src/c.rs) - Alternative version (not used in this task)
- [src/d.rs](../src/d.rs) - Additional implementation (not used in this task)

## Reference Links

### Project Source Files

**Core files:**
- [src/lib.rs](../src/lib.rs) - 224 lines - Core types, RepoHandle with Arc
- [src/async_task.rs](../src/async_task.rs) - AsyncTask/AsyncStream implementations

**Operation modules:**
- [src/clone.rs](../src/clone.rs) - clone_repo free function
- [src/open.rs](../src/open.rs) - open_repo free function
- [src/commit.rs](../src/commit.rs) - 265 lines - commit free function, Signature type
- [src/merge.rs](../src/merge.rs) - merge free function, MergeOutcome type
- [src/log.rs](../src/log.rs) - 235 lines - log free function with AsyncStream
- [src/add.rs](../src/add.rs) - add free function
- [src/branch.rs](../src/branch.rs) - branch free function
- [src/checkout.rs](../src/checkout.rs) - checkout free function
- [src/fetch.rs](../src/fetch.rs) - fetch free function

**Draft files (integration sources):**
- [src/a.rs](../src/a.rs) - 464 lines - Complete trait definition
- [src/b.rs](../src/b.rs) - 469 lines - Complete runtime implementation

## Implementation Pattern Summary

**Before (free functions only):**
```rust
// Only option: free functions
let repo = clone_repo(opts).await??;
commit(repo, opts).await??;
```

**After (two options):**
```rust
// Option 1: Free functions (unchanged, still works)
let repo = clone_repo(opts).await??;
commit(repo, opts).await??;

// Option 2: Trait-based API (new capability)
let service = GitGixRuntime::new();
let repo = service.clone_repo(opts).await??;
service.commit(repo, opts).await??;
```

Both APIs coexist perfectly. The trait adds testability and extensibility without breaking existing code.
