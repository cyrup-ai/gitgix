//! GitHub Pull Request update operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::pulls::PullRequest;
use octocrab::params;

/// Update an existing pull-request.
#[allow(clippy::too_many_arguments)]
pub fn update_pull_request(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
    title: Option<String>,
    body: Option<String>,
    state: Option<params::pulls::State>,
    base: Option<String>,
    maintainer_can_modify: Option<bool>,
) -> AsyncTask<Result<PullRequest, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());

    spawn_task(async move {
        let pulls_handler = inner.pulls(&owner, &repo);
        let mut req = pulls_handler.update(pr_number);

        if let Some(t) = title {
            req = req.title(t);
        }
        if let Some(b) = body {
            req = req.body(b);
        }
        if let Some(s) = state {
            req = req.state(s);
        }
        if let Some(bs) = base {
            req = req.base(bs);
        }
        if let Some(mcm) = maintainer_can_modify {
            req = req.maintainer_can_modify(mcm);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
