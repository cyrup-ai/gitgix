//! Shared helpers for all integration tests.

use async_task::AsyncTask;
use git_service::{GitGixService, WriteMode}; // ← from Batch C-3
use std::sync::Arc;
use tempfile::TempDir;

/// Create an **isolated, temporary repository** seeded with a single commit.
/// The repo is _not_ bare – a work-tree is required for most workflows.
///
/// # Errors
///
/// Returns an error if:
/// - Temporary directory creation fails
/// - Repository initialization fails
/// - File write operations fail
/// - Git add or commit operations fail
pub async fn seeded_repo() -> Result<(TempDir, Arc<GitGixService>), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()
        .map_err(|e| format!("Failed to create temporary directory: {}", e))?;
    
    let service = Arc::new(
        GitGixService::init_repo(tmp.path())
            .await
            .map_err(|e| format!("Failed to initialize repository: {}", e))?
    );

    // add an initial file + commit so `HEAD` exists
    let file_path = tmp.path().join("README.md");
    tokio::fs::write(&file_path, b"# temp repo\n")
        .await
        .map_err(|e| format!("Failed to write README file: {}", e))?;

    service
        .add(vec![file_path.clone()])
        .await
        .map_err(|e| format!("Failed to git add: {}", e))?;

    service
        .commit("seed", "ci@example.com", "Seed commit")
        .await
        .map_err(|e| format!("Failed to git commit: {}", e))?;

    Ok((tmp, service))
}
