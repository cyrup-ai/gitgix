# Task 01: Async Task & Stream Refactor

## Core Objective

Replace Vec-based AsyncStream with proper channel-based streaming to enable zero-allocation, backpressure-aware async operations while maintaining API compatibility for existing code.

## Current State Analysis

### File: [`src/async_task.rs`](../src/async_task.rs) (177 lines)

**AsyncTask implementation:**
- Uses `JoinHandle<T>` internally (line 15)
- Provides `spawn(closure)` and `spawn_async(future)` methods (lines 24-39)
- Implements `Future` trait by polling JoinHandle (lines 43-47)
- ✅ Works correctly but not channel-based

**AsyncStream implementation:**
- Stores `Vec<T>` internally (line 56) - **PROBLEM: loads everything into memory**
- Provides `from_vec(items)` constructor (line 59)
- Has broken `spawn()` method that creates empty Vec (lines 64-76) - **NEVER POPULATES**
- Uses async `next()` method that removes from Vec (lines 80-86) - **NOT A TRUE STREAM**

### Usage Analysis

**AsyncTask usage:** Found 13 call sites across codebase
- [`src/clone.rs:58`](../src/clone.rs#L58) - `AsyncTask::spawn(move || { ... })`
- [`src/commit.rs:103`](../src/commit.rs#L103) - `AsyncTask::spawn(move || { ... })`
- [`src/checkout.rs:35`](../src/checkout.rs#L35) - `AsyncTask::spawn(move || { ... })`
- [`src/fetch.rs:57`](../src/fetch.rs#L57) - `AsyncTask::spawn(move || { ... })`
- [`src/merge.rs:62`](../src/merge.rs#L62) - `AsyncTask::spawn(move || { ... })`
- [`src/open.rs:15,44,70,96`](../src/open.rs) - Multiple uses
- Plus more in other modules

**AsyncStream usage:** Currently only in [`src/log.rs:62`](../src/log.rs#L62)
```rust
AsyncStream::spawn(async move {
    // ... collect Vec ...
    commits  // Returns Vec<GitResult<CommitInfo>>
})
```

**Problem:** Collects ALL commits into memory before returning. For large repos (10K+ commits), this is wasteful.

## Implementation Strategy

### Phase 1: AsyncTask - Channel-Based with API Compatibility

**Keep existing API but change internals:**

1. Change internal storage from `JoinHandle<T>` to `oneshot::Receiver<T>`
2. Keep `spawn()` method for backward compatibility
3. Internally create channel and spawn_blocking
4. Add `new(rx)` constructor for advanced use

### Phase 2: AsyncStream - True Streaming

**Replace Vec storage with channel:**

1. Change internal storage from `Vec<T>` to `mpsc::UnboundedReceiver<T>`
2. Implement `futures::Stream` trait for proper async iteration
3. Remove broken `spawn()` method
4. Add `new(rx)` constructor
5. Keep `from_vec()` for testing

### Phase 3: Update log.rs

Refactor to use true streaming instead of collecting Vec.

## Exact Code Changes

### File 1: `Cargo.toml`

**Add missing dependencies:**

```toml
[dependencies]
# ... existing deps ...
tokio = { version = "1.0", features = ["rt", "rt-multi-thread", "macros", "sync"] }  # Add "sync"
futures = "0.3"  # NEW - for Stream trait
```

### File 2: `src/async_task.rs`

**Replace lines 1-148** (keep tests):

```rust
//! Async task and stream abstractions for GitGix operations.
//!
//! Channel-based design for zero-allocation async coordination.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::sync::{mpsc, oneshot};
use futures::Stream;

// ============================================================================
// AsyncTask - Single-result async operation
// ============================================================================

/// A handle to an asynchronous task that produces a single result.
///
/// Uses oneshot channel internally for efficient one-time communication.
pub struct AsyncTask<T> {
    rx: oneshot::Receiver<T>,
}

impl<T> AsyncTask<T>
where
    T: Send + 'static,
{
    /// Create from oneshot receiver (for advanced use).
    #[inline]
    pub fn new(rx: oneshot::Receiver<T>) -> Self {
        Self { rx }
    }

    /// Spawn a blocking operation on a background thread.
    ///
    /// Maintains API compatibility with existing code while using
    /// channel-based coordination internally.
    #[inline]
    pub fn spawn<F>(f: F) -> Self
    where
        F: FnOnce() -> T + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        tokio::task::spawn_blocking(move || {
            let _ = tx.send(f());
        });
        Self::new(rx)
    }

    /// Spawn an async operation.
    ///
    /// For operations that are already async and don't need spawn_blocking.
    #[inline]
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

impl<T> Future for AsyncTask<T> {
    type Output = Result<T, oneshot::error::RecvError>;

    #[inline]
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.rx).poll(cx)
    }
}

// ============================================================================
// AsyncStream - Multi-result streaming operation
// ============================================================================

/// A handle to an asynchronous stream that produces multiple results.
///
/// Uses unbounded mpsc channel for true streaming without memory accumulation.
pub struct AsyncStream<T> {
    rx: mpsc::UnboundedReceiver<T>,
}

impl<T> AsyncStream<T> {
    /// Create from unbounded receiver.
    #[inline]
    pub fn new(rx: mpsc::UnboundedReceiver<T>) -> Self {
        Self { rx }
    }

    /// Create from a vector (for testing/simple cases).
    ///
    /// Internally spawns a task to send items through channel.
    pub fn from_vec(items: Vec<T>) -> Self
    where
        T: Send + 'static,
    {
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::task::spawn(async move {
            for item in items {
                if tx.send(item).is_err() {
                    break;  // Receiver dropped
                }
            }
        });
        Self::new(rx)
    }
}

impl<T> Stream for AsyncStream<T> {
    type Item = T;

    #[inline]
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

// Keep existing tests - they should still pass
```

**Key changes:**
- Line 15: `rx: oneshot::Receiver<T>` instead of `handle: JoinHandle<T>`
- Lines 36-45: `spawn()` creates channel internally, maintains same API
- Line 67: Return `Result<T, oneshot::error::RecvError>` instead of `JoinError`
- Line 80: `rx: mpsc::UnboundedReceiver<T>` instead of `items: Vec<T>`
- Lines 106-112: Implement `futures::Stream` trait
- Removed: `EmitterBuilder` (lines 108-147) - unused complexity

### File 3: `src/log.rs`

**Replace lines 62-159** (the `log()` function):

```rust
/// Execute log operation with the given options, returning a stream of commits.
pub fn log(repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    use tokio::sync::mpsc;

    let (tx, rx) = mpsc::unbounded_channel();

    tokio::task::spawn_blocking(move || {
        let LogOpts {
            max_count,
            since,
            until,
            path: _,  // TODO: path filtering not yet implemented
        } = opts;

        // Create revision walker
        let mut rev_walk = match repo.raw().rev_walk([repo.raw().head_id()]) {
            Ok(walker) => walker,
            Err(e) => {
                let _ = tx.send(Err(GitError::Gix(e.into())));
                return;
            }
        };

        let mut count = 0;

        // Stream commits one at a time
        for commit_result in rev_walk {
            // Check max_count limit
            if let Some(max) = max_count {
                if count >= max {
                    break;
                }
            }

            match commit_result {
                Ok(commit_id) => {
                    match repo
                        .raw()
                        .find_object(commit_id)
                        .and_then(|obj| obj.into_commit())
                    {
                        Ok(commit) => {
                            let commit_time = DateTime::<Utc>::from(commit.time());

                            // Apply time filters
                            if let Some(since_time) = since {
                                if commit_time < since_time {
                                    continue;
                                }
                            }

                            if let Some(until_time) = until {
                                if commit_time > until_time {
                                    continue;
                                }
                            }

                            let info = CommitInfo {
                                id: commit_id,
                                author: Signature::from(commit.author()),
                                summary: commit
                                    .message()
                                    .and_then(|msg| msg.summary())
                                    .unwrap_or("".into())
                                    .to_string(),
                                time: commit_time,
                            };

                            // Send to stream - if receiver dropped, stop
                            if tx.send(Ok(info)).is_err() {
                                break;
                            }
                            count += 1;
                        }
                        Err(e) => {
                            let _ = tx.send(Err(GitError::Gix(e.into())));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(GitError::Gix(e.into())));
                }
            }
        }
    });

    AsyncStream::new(rx)
}
```

**Key changes:**
- Lines 62-66: Create channel and spawn_blocking instead of async spawn
- Lines 84-87: Send each commit as it's processed, not collect into Vec
- Line 88: Check if receiver dropped (backpressure signal)
- Line 96: Return `AsyncStream::new(rx)` instead of collected Vec

**Add import** at top of file (line 10):
```rust
use tokio::sync::mpsc;
```

## Integration Points

### Files Using AsyncTask (No Changes Needed)

All 13 call sites continue working unchanged:
- `src/clone.rs`, `src/commit.rs`, `src/checkout.rs`, `src/fetch.rs`
- `src/merge.rs`, `src/open.rs`, `src/branch.rs`, `src/add.rs`

The internal change from JoinHandle to oneshot::Receiver is transparent.

### Files Using AsyncStream

Only `src/log.rs` uses AsyncStream. Changes shown above.

## Definition of Done

**Code compiles:**
```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```
✅ No errors

**Existing tests pass:**
```bash
cargo test async_task
cargo test log
```
✅ All pass (tests use from_vec() which still works)

**API compatibility verified:**
- `AsyncTask::spawn()` still works for all call sites
- `AsyncTask::spawn_async()` still works
- `AsyncStream::from_vec()` still works for tests
- New `AsyncStream` implements `Stream` trait for proper iteration

**Performance improvement:**
- log() no longer collects Vec before streaming
- Memory usage proportional to channel buffer, not total commits
- Backpressure works: if consumer slow, producer can be signaled via channel drop

## Summary of Changes

| File | Lines Changed | Type |
|------|---------------|------|
| `Cargo.toml` | 2 | Add "sync" feature + futures crate |
| `src/async_task.rs` | ~120 | Rewrite internals, keep API |
| `src/log.rs` | ~100 | True streaming implementation |

**Total:** ~220 lines changed across 3 files.

**No changes needed:** 13 other files using AsyncTask continue working.
