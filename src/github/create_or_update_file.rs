//! GitHub File creation/update operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::repos::FileUpdate as FileUpdateResponse;

/// Create **or** update a single file.
#[allow(clippy::too_many_arguments)]
pub fn create_or_update_file(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    path: impl Into<String>,
    message: impl Into<String>,
    content: impl Into<String>,
    branch: Option<String>,
    sha: Option<String>,
) -> AsyncTask<Result<FileUpdateResponse, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo, path, message, content) = (
        owner.into(),
        repo.into(),
        path.into(),
        message.into(),
        content.into(),
    );
    spawn_task(async move {
        let handler = inner.repos(&owner, &repo);
        let mut builder = if let Some(existing_sha) = sha {
            handler.update_file(&path, &message, content.as_bytes(), existing_sha)
        } else {
            handler.create_file(&path, &message, content.as_bytes())
        };

        if let Some(b) = branch {
            builder = builder.branch(b);
        }

        Ok(builder.send().await.map_err(GitHubError::from)?)
    })
}
