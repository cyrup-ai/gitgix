//! GitHub Pull Request creation operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::pulls::PullRequest;

/// Create a pull-request.
#[allow(clippy::too_many_arguments)]
pub fn create_pull_request(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    title: impl Into<String>,
    body: Option<String>,
    head: impl Into<String>,
    base: impl Into<String>,
    draft: Option<bool>,
    maintainer_can_modify: Option<bool>,
) -> AsyncTask<Result<PullRequest, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());
    let title = title.into();
    let head = head.into();
    let base = base.into();

    spawn_task(async move {
        let handler = inner.pulls(&owner, &repo);
        let mut req = handler.create(&head, &base, &title);

        req = req.body(body.unwrap_or_default());

        if let Some(d) = draft {
            req = req.draft(d);
        }
        if let Some(mcm) = maintainer_can_modify {
            req = req.maintainer_can_modify(mcm);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
