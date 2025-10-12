//! GitHub Issue update operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::issues::Issue;
use octocrab::models::IssueState;

/// Update an existing issue.
#[allow(clippy::too_many_arguments)]
pub fn update_issue(
    client: GitHubClient,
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
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();
    spawn_task(async move {
        let handler = inner.issues(&owner, &repo);
        let mut req = handler.update(issue_number);

        if let Some(ref t) = title {
            req = req.title(t.as_str());
        }
        if let Some(ref b) = body {
            req = req.body(b.as_str());
        }
        if let Some(s) = state {
            req = req.state(s);
        }
        if let Some(ref lbs) = labels {
            req = req.labels(lbs.as_slice());
        }
        if let Some(ref asgs) = assignees {
            req = req.assignees(asgs.as_slice());
        }
        if let Some(ms) = milestone {
            req = req.milestone(ms);
        }

        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
