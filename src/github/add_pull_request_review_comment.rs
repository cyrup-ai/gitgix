//! GitHub Pull Request review comment creation operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;

/// Add a single review comment (or reply).
#[allow(clippy::too_many_arguments)]
pub fn add_pull_request_review_comment(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
    body: impl Into<String>,
    commit_id: Option<String>,
    path: Option<String>,
    line: Option<u32>,
    side: Option<String>,
    start_line: Option<u32>,
    start_side: Option<String>,
    subject_type: Option<String>,
    in_reply_to: Option<u64>,
) -> AsyncTask<Result<octocrab::models::pulls::ReviewComment, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());
    let body_str = body.into();

    spawn_task(async move {
        // If this is a reply to an existing comment, use reply_to_comment
        if let Some(comment_id) = in_reply_to {
            return Ok(inner
                .pulls(&owner, &repo)
                .reply_to_comment(pr_number, octocrab::models::CommentId(comment_id), body_str)
                .await
                .map_err(GitHubError::from)?);
        }

        // Otherwise, create a new review comment via direct POST
        let mut comment_data = serde_json::json!({
            "body": body_str,
        });

        if let Some(cid) = commit_id {
            comment_data["commit_id"] = serde_json::json!(cid);
        }
        if let Some(p) = path {
            comment_data["path"] = serde_json::json!(p);
        }
        if let Some(l) = line {
            comment_data["line"] = serde_json::json!(l);
        }
        if let Some(s) = side {
            comment_data["side"] = serde_json::json!(s);
        }
        if let Some(sl) = start_line {
            comment_data["start_line"] = serde_json::json!(sl);
        }
        if let Some(ss) = start_side {
            comment_data["start_side"] = serde_json::json!(ss);
        }
        if let Some(st) = subject_type {
            comment_data["subject_type"] = serde_json::json!(st);
        }

        Ok(inner
            .post(
                format!("/repos/{owner}/{repo}/pulls/{pr_number}/comments"),
                Some(&comment_data),
            )
            .await
            .map_err(GitHubError::from)?)
    })
}
