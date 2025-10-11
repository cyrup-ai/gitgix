//! Runtime module
//!
//! Provides async task execution and streaming primitives.

pub mod async_task;
// pub mod runtime; // Commented out - not yet integrated

// Re-export async task types
pub use async_task::{AsyncStream, AsyncTask, EmitterBuilder};
