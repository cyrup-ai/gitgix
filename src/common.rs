//! Shared helpers for all integration tests.

use async_task::AsyncTask;
use git_service::{GitGixService, WriteMode}; // ← from Batch C-3
use std::sync::Arc;
use tempfile::TempDir;

/// Create an **isolated, temporary repository** seeded with a single commit.
/// The repo is _not_ bare – a work-tree is required for most workflows.
pub async fn seeded_repo() -> (TempDir, Arc<GitGixService>) {
    let tmp = TempDir::new().expect("temp dir");
    let service = Arc::new(GitGixService::init_repo(tmp.path()).await.expect("init"));

    // add an initial file + commit so `HEAD` exists
    let file_path = tmp.path().join("README.md");
    tokio::fs::write(&file_path, b"# temp repo\n")
        .await
        .expect("write");

    service.add(vec![file_path.clone()]).await.expect("git add");

    service
        .commit("seed", "ci@example.com", "Seed commit")
        .await
        .expect("git commit");

    (tmp, service)
}
