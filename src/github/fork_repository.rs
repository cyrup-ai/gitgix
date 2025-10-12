//! GitHub Repository forking operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::Repository;

/// Fork a repository.
pub fn fork_repository(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    organization: Option<String>,
) -> AsyncTask<Result<Repository, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo) = (owner.into(), repo.into());
    spawn_task(async move {
        let repo_handler = inner.repos(&owner, &repo);
        let mut fork_builder = repo_handler.create_fork();

        if let Some(org) = organization {
            fork_builder = fork_builder.organization(org);
        }

        Ok(fork_builder.send().await.map_err(GitHubError::from)?)
    })
}
