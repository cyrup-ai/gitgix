//! GitHub Branch creation operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::params::repos::Reference;
use std::sync::Arc;

/// Create a new branch from an existing SHA.
pub fn create_branch(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    branch: impl Into<String>,
    sha: impl Into<String>,
) -> AsyncTask<Result<Reference, GitHubError>> {
    let (owner, repo, branch, sha) = (owner.into(), repo.into(), branch.into(), sha.into());
    spawn_task(async move {
        let data = serde_json::json!({
            "ref": format!("refs/heads/{branch}"),
            "sha": sha,
        });
        Ok(inner
            .post(format!("repos/{owner}/{repo}/git/refs"), &data)
            .await
            .map_err(GitHubError::from)?)
    })
}
