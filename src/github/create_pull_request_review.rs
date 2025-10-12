//! GitHub Pull Request review creation operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::pulls::{Review, ReviewAction};

/// Create a PR review (APPROVE, REQUEST_CHANGES, COMMENT).
pub fn create_pull_request_review(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
    body: Option<String>,
    event: ReviewAction,
    commit_id: Option<String>,
    comments: Option<Vec<octocrab::models::pulls::ReviewComment>>,
) -> AsyncTask<Result<Review, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());

    spawn_task(async move {
        let mut review_data = serde_json::json!({
            "event": event,
        });

        if let Some(b) = body {
            review_data["body"] = serde_json::json!(b);
        }
        if let Some(cid) = commit_id {
            review_data["commit_id"] = serde_json::json!(cid);
        }
        if let Some(cmnts) = comments {
            review_data["comments"] = serde_json::json!(cmnts);
        }

        Ok(inner
            .post(
                format!("/repos/{owner}/{repo}/pulls/{pr_number}/reviews"),
                Some(&review_data),
            )
            .await
            .map_err(GitHubError::from)?)
    })
}
