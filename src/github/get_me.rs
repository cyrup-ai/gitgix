//! GitHub authenticated user retrieval operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::Author;

/// Get details of the authenticated GitHub user.
///
/// Calls the `/user` endpoint to retrieve information about the user
/// associated with the provided authentication token.
///
/// # Example
/// ```rust
/// let client = GitHubClient::with_token("token")?;
/// let task = get_me(client);
/// let user = task.await??;
/// println!("Authenticated as: {}", user.login);
/// ```
pub fn get_me(client: GitHubClient) -> AsyncTask<Result<Author, GitHubError>> {
    let inner = client.raw().clone();
    spawn_task(async move {
        let user = inner.current().user().await.map_err(GitHubError::from)?;
        Ok(user)
    })
}
