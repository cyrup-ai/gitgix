//! GitHub Pull Request creation operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::pulls::PullRequest;
use std::sync::Arc;

/// Create a pull-request.
#[allow(clippy::too_many_arguments)]
pub fn create_pull_request(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    title: impl Into<String>,
    body: Option<String>,
    head: impl Into<String>,
    base: impl Into<String>,
    draft: Option<bool>,
    maintainer_can_modify: Option<bool>,
) -> AsyncTask<Result<PullRequest, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());
    let title = title.into();
    let head = head.into();
    let base = base.into();

    spawn_task(async move {
        let mut req = inner
            .pulls(&owner, &repo)
            .create(&head, &base, &title)
            .body(body.unwrap_or_default());

        if let Some(d) = draft {
            req = req.draft(d);
        }
        if let Some(mcm) = maintainer_can_modify {
            req = req.maintainer_can_modify(mcm);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
