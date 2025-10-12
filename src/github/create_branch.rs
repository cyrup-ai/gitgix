//! GitHub Branch creation operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::repos::Ref;
use octocrab::params::repos::Reference;

/// Create a new branch from an existing SHA.
pub fn create_branch(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    branch: impl Into<String>,
    sha: impl Into<String>,
) -> AsyncTask<Result<Ref, GitHubError>> {
    let inner = client.raw().clone();
    let (owner, repo, branch, sha) = (owner.into(), repo.into(), branch.into(), sha.into());
    spawn_task(async move {
        let reference = Reference::Branch(branch);
        Ok(inner
            .repos(&owner, &repo)
            .create_ref(&reference, sha)
            .await
            .map_err(GitHubError::from)?)
    })
}
