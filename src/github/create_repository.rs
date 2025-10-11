//! GitHub Repository creation operation.

use crate::async_task::AsyncTask;
use crate::github::{error::GitHubError, util::spawn_task};
use octocrab::models::repos::Repository;
use std::sync::Arc;

/// Create a repository (user scope).
pub fn create_repository(
    inner: Arc<octocrab::Octocrab>,
    name: impl Into<String>,
    description: Option<String>,
    private: Option<bool>,
    auto_init: Option<bool>,
) -> AsyncTask<Result<Repository, GitHubError>> {
    let name = name.into();
    spawn_task(async move {
        let mut req = inner.repos("").create(&name);
        if let Some(desc) = description {
            req = req.description(desc);
        }
        if let Some(privy) = private {
            req = req.private(privy);
        }
        if let Some(ai) = auto_init {
            req = req.auto_init(ai);
        }
        Ok(req.send().await.map_err(GitHubError::from)?)
    })
}
