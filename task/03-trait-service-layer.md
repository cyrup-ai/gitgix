# Task 03: Trait-Based Service Layer

## Objective
Add `GitGixService` trait abstraction for testability, mockability, and clean architecture.

## Why Traits?

**Benefits:**
1. **Testability** - Mock implementations for unit tests
2. **Swappable backends** - Could add libgit2 implementation alongside gix
3. **Compile-time polymorphism** - Zero runtime cost
4. **Clean separation** - Interface vs implementation

## Required Changes

### 1. Add Service Trait to lib.rs

**Location:** `src/lib.rs` (after type definitions)

**Implementation:**
```rust
/// Async, channel-based Git service mirroring CLI verbs.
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
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;

    // History
    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}
```

### 2. Keep Free Functions for Ergonomics

**Keep existing API:**
```rust
// Still export free functions for backward compatibility
pub fn clone_repo(opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
    GitGixRuntime::default().clone_repo(opts)
}
```

This allows users to choose:
```rust
// Option A: Free functions (simple)
let task = gitgix::clone_repo(opts);

// Option B: Trait-based (testable)
let service: Box<dyn GitGixService> = Box::new(GitGixRuntime::new());
let task = service.clone_repo(opts);
```

### 3. Re-export from lib.rs

Add to exports:
```rust
pub use runtime::GitGixRuntime;

// Re-export trait for trait bounds
pub use GitGixService;
```

## Validation Criteria

✅ GitGixService trait defines all 9 operations  
✅ Trait is Send + Sync + 'static for tokio compatibility  
✅ Free functions delegate to default runtime  
✅ Both APIs work in examples  
✅ No breaking changes to existing users  

## Example Usage

**Before (still works):**
```rust
use gitgix::*;

let task = clone_repo(CloneOpts::new("url", "/path"));
let handle = task.await??;
```

**After (new option):**
```rust
use gitgix::*;

// Explicit service instance
let service = GitGixRuntime::new();
let task = service.clone_repo(CloneOpts::new("url", "/path"));
let handle = task.await??;
```

**Testing (new capability):**
```rust
struct MockGitService;

impl GitGixService for MockGitService {
    fn clone_repo(&self, _opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        // Return mock data for tests
        AsyncTask::spawn_async(async {
            Ok(RepoHandle::new(create_test_repo()))
        })
    }
    // ... implement other methods
}

#[tokio::test]
async fn test_my_feature() {
    let service = MockGitService;
    let result = service.clone_repo(CloneOpts::new("", "")).await;
    // Test without touching filesystem!
}
```

## Dependencies
- Task 01 complete (AsyncTask/AsyncStream)
- Task 02 complete (Arc-based RepoHandle)

## Estimated Complexity
**Low** - Just trait definition and delegation functions.
