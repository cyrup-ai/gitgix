//! Async task and stream abstractions for GitGix operations.
//!
//! This module provides `AsyncTask` and `AsyncStream` wrappers that allow
//! Git operations to be executed asynchronously without blocking the caller.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::task::JoinHandle;

/// A handle to an asynchronous task that produces a single result.
///
/// This wraps a Tokio task and provides a simple interface for awaiting
/// the result of a Git operation.
pub struct AsyncTask<T> {
    handle: JoinHandle<T>,
}

impl<T> AsyncTask<T>
where
    T: Send + 'static,
{
    /// Spawn a blocking operation on a background thread.
    pub fn spawn<F>(f: F) -> Self
    where
        F: FnOnce() -> T + Send + 'static,
    {
        let handle = tokio::task::spawn_blocking(f);
        Self { handle }
    }

    /// Spawn an async operation.
    pub fn spawn_async<F>(future: F) -> Self
    where
        F: Future<Output = T> + Send + 'static,
    {
        let handle = tokio::task::spawn(future);
        Self { handle }
    }
}

impl<T> Future for AsyncTask<T> {
    type Output = Result<T, tokio::task::JoinError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.handle).poll(cx)
    }
}

/// A handle to an asynchronous stream that produces multiple results.
///
/// This provides a simple interface for streaming results from Git operations
/// like log traversal.
pub struct AsyncStream<T> {
    items: Vec<T>,
}

impl<T> AsyncStream<T> {
    /// Create a new stream from a vector of items.
    pub fn from_vec(items: Vec<T>) -> Self {
        Self { items }
    }

    /// Spawn an async operation that produces a vector of items.
    pub fn spawn<F>(future: F) -> Self
    where
        F: Future<Output = Vec<T>> + Send + 'static,
        T: Send + 'static,
    {
        // For now, we'll collect all items at once
        // In a real implementation, this could be a proper async stream
        let handle = tokio::task::spawn(future);

        // This is a simplified implementation - in practice, you'd want
        // to use a proper stream abstraction like futures::Stream
        Self { items: Vec::new() }
    }

    /// Get the next item from the stream.
    pub async fn next(&mut self) -> Option<T> {
        if !self.items.is_empty() {
            Some(self.items.remove(0))
        } else {
            None
        }
    }
}

impl<T> AsyncStream<T>
where
    T: Send + 'static,
{
    /// Create a stream from an async closure that produces items.
    pub fn spawn_with_items<F>(items: Vec<T>) -> Self
    where
        F: Future<Output = Vec<T>> + Send + 'static,
    {
        Self { items }
    }
}

// Helper struct for building streams with emitters
pub struct EmitterBuilder<T> {
    producer: Box<
        dyn Fn() -> Pin<
                Box<
                    dyn Future<Output = Result<Vec<T>, Box<dyn std::error::Error + Send + Sync>>>
                        + Send,
                >,
            > + Send
            + Sync,
    >,
}

impl<T> EmitterBuilder<T>
where
    T: Send + 'static,
{
    pub fn new<F>(producer: F) -> Self
    where
        F: Fn() -> Pin<
                Box<
                    dyn Future<Output = Result<Vec<T>, Box<dyn std::error::Error + Send + Sync>>>
                        + Send,
                >,
            > + Send
            + Sync
            + 'static,
    {
        Self {
            producer: Box::new(producer),
        }
    }

    pub fn emit<U, E>(
        self,
        map_fn: impl Fn(T) -> U + Send + Sync + 'static,
        _error_fn: impl Fn(Box<dyn std::error::Error + Send + Sync>) -> () + Send + Sync + 'static,
    ) -> AsyncStream<U>
    where
        U: Send + 'static,
    {
        // This is a simplified implementation
        // In practice, you'd want to properly handle the async execution
        AsyncStream::from_vec(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_async_task_spawn() {
        let task = AsyncTask::spawn(|| 42);
        let result = task.await.unwrap();
        assert_eq!(result, 42);
    }

    #[tokio::test]
    async fn test_async_task_spawn_async() {
        let task = AsyncTask::spawn_async(async { 42 });
        let result = task.await.unwrap();
        assert_eq!(result, 42);
    }

    #[tokio::test]
    async fn test_async_stream_from_vec() {
        let mut stream = AsyncStream::from_vec(vec![1, 2, 3]);

        assert_eq!(stream.next().await, Some(1));
        assert_eq!(stream.next().await, Some(2));
        assert_eq!(stream.next().await, Some(3));
        assert_eq!(stream.next().await, None);
    }
}
