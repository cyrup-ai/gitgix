//! GitHub Issue retrieval operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::issues::Issue;

/// Get a single issue.
pub fn get_issue(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    issue_number: u64,
) -> AsyncTask<Result<Issue, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();
    spawn_task(async move {
        let issue = inner
            .issues(&owner, &repo)
            .get(issue_number)
            .await
            .map_err(GitHubError::from)?;
        Ok(issue)
    })
}
