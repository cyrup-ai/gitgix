//! GitHub File creation/update operation.

use crate::runtime::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::repos::FileUpdate as FileUpdateResponse;
use octocrab::params::repos::{CreateFile, FileUpdate as FileUpdateParams};
use std::sync::Arc;

/// Create **or** update a single file.
#[allow(clippy::too_many_arguments)]
pub fn create_or_update_file(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    path: impl Into<String>,
    message: impl Into<String>,
    content: impl Into<String>,
    branch: Option<String>,
    sha: Option<String>,
) -> AsyncTask<Result<FileUpdateResponse, GitHubError>> {
    let (owner, repo, path, message, content) = (
        owner.into(),
        repo.into(),
        path.into(),
        message.into(),
        content.into(),
    );
    spawn_task(async move {
        let mut file = CreateFile::new(message, content);
        if let Some(b) = branch {
            file = file.branch(b);
        }
        let handler = inner.repos(&owner, &repo);
        if let Some(existing_sha) = sha {
            let update = FileUpdateParams::new(existing_sha, file);
            Ok(handler
                .update_file(&path, &update)
                .await
                .map_err(GitHubError::from)?)
        } else {
            Ok(handler
                .create_file(&path, &file)
                .await
                .map_err(GitHubError::from)?)
        }
    })
}
