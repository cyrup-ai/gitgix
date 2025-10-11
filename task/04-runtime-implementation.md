# Task 04: Perfect Runtime Implementation

## Objective
Create `src/runtime.rs` - the definitive implementation of `GitGixService` with ALL bugs fixed, ALL features complete, zero stubs.

## Source Material
- Merge best code from `a.rs` (trait/types) + `b.rs` (implementation)
- Fix all identified bugs
- Add missing features
- Follow all coding guidelines

## Critical Bugs to Fix

### Bug #1: Wrong Spawn Mechanism (b.rs line 38)

**Problem:**
```rust
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    T: Send + 'static,
    F: std::future::Future<Output = GitResult<T>> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {  // ❌ WRONG for blocking I/O
        let _ = tx.send(work.await);
    });
    AsyncTask::new(rx)
}
```

**Fixed:**
```rust
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    T: Send + 'static,
    F: FnOnce() -> GitResult<T> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let _ = tx.send(work());
    });
    AsyncTask::new(rx)
}
```

**Change all call sites from:**
```rust
spawn_task(async move { /* blocking work */ })
```

**To:**
```rust
spawn_task(move || { /* blocking work */ })
```

### Bug #2: Broken log() Streaming (b.rs lines 410-467)

**Problem:**
```rust
fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    spawn_stream(async move {
        // ...
        let _ = repo.raw().worktree().unwrap().tx().0.send(Ok(info));  // ❌ DOESN'T EXIST
    })
}
```

**Fixed Implementation:**
```rust
fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    let (tx, rx) = mpsc::unbounded_channel();
    
    tokio::task::spawn_blocking(move || {
        let walker_result = repo.raw().rev_walk(
            gix::traverse::commit::simple::Sorting::ByCommitTimeNewestFirst
        );
        
        let mut walker = match walker_result {
            Ok(w) => w,
            Err(e) => {
                let _ = tx.send(Err(GitError::from(e)));
                return;
            }
        };
        
        // Apply filters
        if let Some(max) = opts.max_count {
            walker = walker.take(max);
        }
        
        // Walk commits and send through channel
        for commit_result in walker {
            match commit_result {
                Ok((commit_id, _)) => {
                    let commit = match repo.raw().find_object(commit_id) {
                        Ok(obj) => match obj.try_into_commit() {
                            Ok(c) => c,
                            Err(_) => continue,
                        },
                        Err(e) => {
                            let _ = tx.send(Err(GitError::from(e)));
                            continue;
                        }
                    };
                    
                    let info = CommitInfo {
                        id: commit_id,
                        author: Signature::from(commit.author().to_owned()),
                        summary: commit.message_summary().to_string(),
                        time: DateTime::<Utc>::from(commit.time()),
                    };
                    
                    if tx.send(Ok(info)).is_err() {
                        break; // Receiver dropped
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(GitError::from(e)));
                    break;
                }
            }
        }
    });
    
    AsyncStream::new(rx)
}
```

### Bug #3: Hardcoded Panics

**Find and fix all:**
```rust
// WRONG:
.expect("walker")
.unwrap()
.unwrap_or_else(|| Path::new(""))

// RIGHT:
.map_err(|e| GitError::from(e))?
.ok_or_else(|| GitError::InvalidInput("...".into()))?
```

### Bug #4: Missing Error Conversions

Add comprehensive `From` impls in lib.rs:
```rust
impl From<gix::open::Error> for GitError { /* ... */ }
impl From<gix::clone::Error> for GitError { /* ... */ }
impl From<gix::remote::find::Error> for GitError { /* ... */ }
impl From<gix::reference::find::existing::Error> for GitError { /* ... */ }
impl From<gix::object::find::Error> for GitError { /* ... */ }
// ... add all gix error types used
```

## File Structure

**Create:** `src/runtime.rs` (new file)

```rust
//! GitGixRuntime - High-performance gix-based Git service implementation.
//!
//! Zero-allocation Arc-based repository sharing, proper async/blocking 
//! separation, true streaming for unbounded operations.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use gix::remote::Direction;
use gix::progress::Discard;
use tokio::sync::{mpsc, oneshot};

use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts,
    CommitId, CommitInfo, CommitOpts, FetchOpts, GitError, GitGixService,
    GitResult, LogOpts, MergeOpts, MergeOutcome, RepoHandle, Signature,
};

// Spawn helpers
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    T: Send + 'static,
    F: FnOnce() -> GitResult<T> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let _ = tx.send(work());
    });
    AsyncTask::new(rx)
}

#[derive(Debug, Clone, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    #[inline]
    pub fn new() -> Self {
        Self
    }
}

impl GitGixService for GitGixRuntime {
    // ... implement all 9 methods with all fixes applied
}
```

## Implementation Checklist

### All Methods Must Have:
- ✅ Zero `unwrap()` or `expect()`
- ✅ Proper error propagation with `?`
- ✅ `#[inline]` on trivial helpers
- ✅ Complete implementations (no TODOs, FIXMEs, or "for now" comments)
- ✅ Use `spawn_task` correctly with closures, not async blocks
- ✅ Handle all option fields (no ignoring with `_`)

### Clone Implementation Must:
- ✅ Handle `opts.bare` correctly
- ✅ Handle `opts.shallow` with proper depth
- ✅ Handle `opts.branch` for specific branch cloning
- ✅ Use `Discard` progress handler (no output)
- ✅ Return Arc-wrapped RepoHandle

### Fetch Implementation Must:
- ✅ Handle `opts.prune` for pruning deleted refs
- ✅ Handle `opts.refspecs` for custom refspecs
- ✅ Use proper connection and receive flow

### Commit Implementation Must:
- ✅ Handle `opts.amend` for amending last commit
- ✅ Handle `opts.all` for auto-staging
- ✅ Handle custom `opts.author` and `opts.committer`
- ✅ Fall back to config defaults when not provided
- ✅ Convert chrono DateTime to gix::date::Time correctly

### Merge Implementation Must:
- ✅ Detect fast-forward with `merge_base`
- ✅ Handle `opts.no_ff` to force merge commit
- ✅ Handle `opts.squash` mode
- ✅ Handle `opts.commit` flag
- ✅ Use proper `CommitMerge` API from gix

### Branch Implementation Must:
- ✅ Handle `opts.start_point` for branch creation point
- ✅ Handle `opts.force` for overwriting existing
- ✅ Handle `opts.track` for setting upstream
- ✅ Handle `opts.checkout` for switching to new branch
- ✅ Use reference transactions properly

### Log Implementation Must:
- ✅ Use proper streaming with mpsc channel
- ✅ Handle `opts.max_count` to limit results
- ✅ Handle `opts.since` for date filtering
- ✅ Handle `opts.until` for date filtering
- ✅ Handle `opts.path` for path-specific history
- ✅ Send results through channel, not fake worktree API
- ✅ Handle receiver drop (stop iteration)

## Validation Criteria

✅ All 9 trait methods implemented  
✅ Zero panics (no unwrap/expect in src/)  
✅ All option fields used (no `_` ignores)  
✅ All error types have From implementations  
✅ Uses spawn_blocking correctly for all I/O  
✅ Log streaming works with real channel  
✅ Compiles without warnings  
✅ Passes all type checks  

## Testing Requirements

Create `tests/runtime_test.rs` with:
- Clone bare and non-bare repos
- Fetch with and without prune
- Commit with custom signatures
- Branch with tracking
- Merge fast-forward and merge commit
- Log with filters
- All tests use real filesystem (in tmp dir)
- All tests verify results completely

## Performance Requirements

**Benchmark:** 100 sequential operations on same repo
- Must complete in <100ms on SSD
- Memory usage <50MB for test repo
- Zero memory leaks (Arc refcount returns to 1)

## Dependencies
- Task 01 complete (AsyncTask/AsyncStream)
- Task 02 complete (Arc RepoHandle)
- Task 03 complete (GitGixService trait)

## Estimated Complexity
**High** - This is the core implementation with all features.

## Code Quality Gates

Before considering complete:
1. Run `cargo clippy -- -D warnings` → Must pass
2. Run `cargo test` → All tests pass
3. Run `cargo bench` → Performance targets met
4. Review with ultrathink → No "future improvements" needed
5. Manual code review → Every line verified
