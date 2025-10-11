//! GitHub Repository forking operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::repos::Repository;
use std::sync::Arc;

/// Fork a repository.
pub fn fork_repository(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    organization: Option<String>,
) -> AsyncTask<Result<Repository, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());
    spawn_task(async move {
        Ok(inner
            .repos(&owner, &repo)
            .forks()
            .create(organization.as_deref())
            .await
            .map_err(GitHubError::from)?)
    })
}
