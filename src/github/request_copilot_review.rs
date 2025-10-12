//! GitHub Copilot review request operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;

/// Request Copilot review (experimental).
pub fn request_copilot_review(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
) -> AsyncTask<Result<(), GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());

    spawn_task(async move {
        // Raw endpoint until Octocrab exposes it natively.
        let route = format!(
            "repos/{owner}/{repo}/pulls/{pr_number}/copilot-review",
            owner = owner,
            repo = repo,
            pr_number = pr_number
        );

        inner
            .post::<(), ()>(route, Some(&()))
            .await
            .map_err(GitHubError::from)?;
        Ok(())
    })
}
