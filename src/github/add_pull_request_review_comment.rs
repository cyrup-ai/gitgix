//! GitHub Pull Request review comment creation operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use std::sync::Arc;

/// Add a single review comment (or reply).
#[allow(clippy::too_many_arguments)]
pub fn add_pull_request_review_comment(
    inner: Arc<octocrab::Octocrab>,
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
    let (owner, repo) = (owner.into(), repo.into());
    let body = body.into();

    spawn_task(async move {
        let mut builder = inner
            .pulls(&owner, &repo)
            .create_review_comment(pr_number, body);

        if let Some(rid) = in_reply_to {
            builder = builder.in_reply_to(rid);
        } else {
            builder = builder
                .commit_id(
                    commit_id.ok_or_else(|| GitHubError::Custom("commit_id required".into()))?,
                )
                .path(path.ok_or_else(|| GitHubError::Custom("path required".into()))?);

            if let Some(l) = line {
                builder = builder.line(l);
            }
            if let Some(s) = side {
                builder = builder.side(s);
            }
            if let Some(sl) = start_line {
                builder = builder.start_line(sl);
            }
            if let Some(ss) = start_side {
                builder = builder.start_side(ss);
            }
            if let Some(st) = subject_type {
                builder = builder.subject_type(st);
            }
        }

        Ok(builder.send().await.map_err(GitHubError::from)?)
    })
}
