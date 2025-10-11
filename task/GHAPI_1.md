# GHAPI_1: Add EmitterBuilder to async_task Module

## OBJECTIVE

Implement `EmitterBuilder` in `src/async_task.rs` to support 6 GitHub streaming operations that depend on this component.

**Critical:** EmitterBuilder is currently missing but required by:
- [src/get_issue_comments.rs](../src/get_issue_comments.rs)
- [src/get_pull_request_comments.rs](../src/get_pull_request_comments.rs)
- [src/get_pull_request_files.rs](../src/get_pull_request_files.rs)
- [src/get_pull_request_reviews.rs](../src/get_pull_request_reviews.rs)
- [src/list_issues.rs](../src/list_issues.rs)
- [src/search_issues.rs](../src/search_issues.rs)

## SUBTASK 1: Add Required Imports to async_task.rs

**File:** [src/async_task.rs](../src/async_task.rs)

**Location:** Top of file (around line 6-8, after existing imports)

**What to add:**
```rust
use std::future::Future;
use std::pin::Pin;
```

**Why:** EmitterBuilder needs these types to work with boxed async futures.

**Verification:** Imports exist at top of file.

## SUBTASK 2: Implement EmitterBuilder Struct

**File:** [src/async_task.rs](../src/async_task.rs)

**Location:** After AsyncStream implementation (after line 113, before the `#[cfg(test)]` section)

**What to add:**

```rust
// ============================================================================
// EmitterBuilder - Batch-to-stream conversion for API results
// ============================================================================

/// Builder for converting batch API results into streams.
///
/// Used by GitHub API operations that fetch all results into a Vec
/// and then stream them one at a time to the caller.
pub struct EmitterBuilder<T, E> {
    future_factory: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = Result<Vec<T>, E>> + Send>> + Send>,
}

impl<T, E> EmitterBuilder<T, E>
where
    T: Send + 'static,
    E: Send + 'static,
{
    /// Create a new emitter builder with a future factory.
    ///
    /// The factory returns a pinned future that produces Result<Vec<T>, E>.
    pub fn new(
        future_factory: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = Result<Vec<T>, E>> + Send>> + Send>,
    ) -> Self {
        Self { future_factory }
    }

    /// Emit items from the future result through a stream.
    ///
    /// - `transform`: Function to transform each item (typically identity |v| v)
    /// - `on_error`: Error handler called if the future fails (typically no-op |_| {})
    pub fn emit<F, G>(self, transform: F, on_error: G) -> AsyncStream<Result<T, E>>
    where
        F: Fn(T) -> T + Send + 'static,
        G: Fn(&E) + Send + 'static,
    {
        let (tx, rx) = mpsc::unbounded_channel();
        
        tokio::spawn(async move {
            let future = (self.future_factory)();
            match future.await {
                Ok(items) => {
                    for item in items {
                        let transformed = transform(item);
                        if tx.send(Ok(transformed)).is_err() {
                            break; // Receiver dropped
                        }
                    }
                }
                Err(e) => {
                    on_error(&e);
                    let _ = tx.send(Err(e));
                }
            }
        });

        AsyncStream::new(rx)
    }
}
```

**Why:** 
- Converts batch API operations (that fetch all results into Vec) into streams
- Used by all GitHub operations that return multiple results
- Follows the same pattern as AsyncTask and AsyncStream

**Verification:** EmitterBuilder struct exists in async_task.rs with new() and emit() methods.

## SUBTASK 3: Export EmitterBuilder from lib.rs

**File:** [src/lib.rs](../src/lib.rs)

**Location:** Line 17

**What to change:**
```rust
// OLD:
pub use crate::async_task::{AsyncStream, AsyncTask};

// NEW:
pub use crate::async_task::{AsyncStream, AsyncTask, EmitterBuilder};
```

**Why:** Makes EmitterBuilder available to all modules in the crate.

**Verification:** grep "EmitterBuilder" src/lib.rs shows the export.

## USAGE PATTERN REFERENCE

From [src/get_issue_comments.rs](../src/get_issue_comments.rs):

```rust
use crate::async_task::{AsyncStream, EmitterBuilder};

pub fn get_issue_comments(...) -> AsyncStream<Result<Comment, GitHubError>> {
    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            let mut comments = Vec::new();
            // Fetch all comments into Vec
            Ok(comments)
        })
    }));
    builder.emit(|v| v, |_| {})  // Identity transform, no-op error handler
}
```

## DEFINITION OF DONE

- [ ] `std::future::Future` and `std::pin::Pin` imported in async_task.rs
- [ ] EmitterBuilder struct implemented with `new()` and `emit()` methods
- [ ] EmitterBuilder exported from lib.rs
- [ ] `cargo check` runs without errors in async_task.rs
- [ ] No compilation errors related to EmitterBuilder in this file

## VERIFICATION COMMANDS

```bash
# Verify imports added
grep "use std::future::Future" src/async_task.rs
grep "use std::pin::Pin" src/async_task.rs

# Verify EmitterBuilder exists
grep "pub struct EmitterBuilder" src/async_task.rs

# Verify exported from lib.rs
grep "EmitterBuilder" src/lib.rs

# Check compilation (may have other errors from missing github module)
cargo check 2>&1 | grep "async_task"
```

## CONSTRAINTS

- **NO TESTS:** Do not write unit tests for EmitterBuilder
- **NO BENCHMARKS:** Do not write benchmarks for EmitterBuilder
- **FOCUS:** Only modify src/async_task.rs and the one export line in src/lib.rs

## NOTES

- This is foundational infrastructure for GitHub API operations
- EmitterBuilder won't be fully functional until github module exists (GHAPI_2)
- Pattern matches existing AsyncTask and AsyncStream implementations
- Uses tokio::spawn (not spawn_blocking) since the futures are already async