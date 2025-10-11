//! GitHub Pull Request status retrieval operation.

use crate::runtime::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::CombinedStatus;
use std::sync::Arc;

/// Get combined status for a PR (via HEAD SHA).
pub fn get_pull_request_status(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
) -> AsyncTask<Result<CombinedStatus, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());
    spawn_task(async move {
        let pr = inner
            .pulls(&owner, &repo)
            .get(pr_number)
            .await
            .map_err(GitHubError::from)?;

        let sha = pr
            .head
            .and_then(|h| h.sha)
            .ok_or_else(|| GitHubError::Custom("Missing head SHA".into()))?;

        let status = inner
            .repos(&owner, &repo)
            .combined_status_for_ref(&sha)
            .await
            .map_err(GitHubError::from)?;

        Ok(status)
    })
}
