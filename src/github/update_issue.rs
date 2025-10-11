//! GitHub Issue update operation.

use crate::runtime::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::issues::Issue;
use octocrab::models::IssueState;
use std::sync::Arc;

/// Update an existing issue.
#[allow(clippy::too_many_arguments)]
pub fn update_issue(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    issue_number: u64,
    title: Option<String>,
    body: Option<String>,
    state: Option<IssueState>,
    labels: Option<Vec<String>>,
    assignees: Option<Vec<String>>,
    milestone: Option<u64>,
) -> AsyncTask<Result<Issue, GitHubError>> {
    let owner = owner.into();
    let repo = repo.into();
    spawn_task(async move {
        let mut req = inner.issues(&owner, &repo).update(issue_number);

        if let Some(t) = title {
            req = req.title(t);
        }
        if let Some(b) = body {
            req = req.body(b);
        }
        if let Some(s) = state {
            req = req.state(s);
        }
        if let Some(lbs) = labels {
            req = req.labels(lbs);
        }
        if let Some(asgs) = assignees {
            req = req.assignees(asgs);
        }
        if let Some(ms) = milestone {
            req = req.milestone(ms);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
