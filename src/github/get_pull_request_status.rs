//! GitHub Pull Request status retrieval operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::CombinedStatus;

/// Get combined status for a PR (via HEAD SHA).
pub fn get_pull_request_status(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
) -> AsyncTask<Result<CombinedStatus, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());
    spawn_task(async move {
        let pr = inner
            .pulls(&owner, &repo)
            .get(pr_number)
            .await
            .map_err(GitHubError::from)?;

        let sha = pr.head.sha;

        // Use direct GET since combined_status_for_ref doesn't support raw commit SHAs
        let status: CombinedStatus = inner
            .get(
                format!("/repos/{owner}/{repo}/commits/{sha}/status"),
                None::<&()>,
            )
            .await
            .map_err(GitHubError::from)?;

        Ok(status)
    })
}
