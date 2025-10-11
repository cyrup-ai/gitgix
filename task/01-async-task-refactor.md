# Task 01: Async Task & Stream Refactor

## Objective
Replace Vec-based AsyncStream with proper channel-based streaming to enable zero-allocation, backpressure-aware async operations.

## Current Problems
- `AsyncStream` stores `Vec<T>` - loads entire result set into memory
- No true streaming capability for operations like log traversal
- `AsyncTask` uses `JoinHandle` instead of channel-based coordination

## Required Changes

### 1. Rewrite AsyncTask for Channel-Based Design

**Location:** `src/async_task.rs`

**New Implementation:**
```rust
use tokio::sync::oneshot;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

pub struct AsyncTask<T> {
    rx: oneshot::Receiver<T>,
}

impl<T> AsyncTask<T> {
    /// Create from oneshot receiver
    #[inline]
    pub fn new(rx: oneshot::Receiver<T>) -> Self {
        Self { rx }
    }
}

impl<T> Future for AsyncTask<T> {
    type Output = Result<T, RecvError>;
    
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.rx).poll(cx)
            .map(|res| res.map_err(|_| RecvError))
    }
}

#[derive(Debug)]
pub struct RecvError;
```

### 2. Rewrite AsyncStream for True Streaming

**New Implementation:**
```rust
use tokio::sync::mpsc;
use std::pin::Pin;
use std::task::{Context, Poll};
use futures::Stream;

pub struct AsyncStream<T> {
    rx: mpsc::UnboundedReceiver<T>,
}

impl<T> AsyncStream<T> {
    /// Create from unbounded receiver
    #[inline]
    pub fn new(rx: mpsc::UnboundedReceiver<T>) -> Self {
        Self { rx }
    }
}

impl<T> Stream for AsyncStream<T> {
    type Item = T;
    
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}
```

### 3. Update Cargo.toml Dependencies

Add if missing:
```toml
futures = "0.3"
tokio = { version = "1", features = ["sync", "macros", "rt-multi-thread"] }
```

## Validation Criteria

✅ `AsyncTask` wraps `oneshot::Receiver`  
✅ `AsyncStream` implements `Stream` trait from futures  
✅ No `Vec` storage in AsyncStream  
✅ Zero `unwrap()` or `expect()` in implementation  
✅ All methods properly `#[inline]`  

## Dependencies
None - this is the foundation task.

## Estimated Complexity
**Low** - Straightforward channel wrapper implementation.
