//! GitHub Pull Request review creation operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::pulls::{Review, ReviewEvent};
use std::sync::Arc;

/// Create a PR review (APPROVE, REQUEST_CHANGES, COMMENT).
pub fn create_pull_request_review(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
    body: Option<String>,
    event: ReviewEvent,
    commit_id: Option<String>,
    comments: Option<Vec<octocrab::params::pulls::ReviewComment>>,
) -> AsyncTask<Result<Review, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());

    spawn_task(async move {
        let mut req = inner
            .pulls(&owner, &repo)
            .create_review(pr_number)
            .event(event);

        if let Some(body) = body {
            req = req.body(body);
        }
        if let Some(cid) = commit_id {
            req = req.commit_id(cid);
        }
        if let Some(cmnts) = comments {
            req = req.comments(cmnts);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
