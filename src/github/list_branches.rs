//! GitHub repository branches listing operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::repos::Branch;

/// List branches in a repository.
pub fn list_branches(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    page: Option<u32>,
    per_page: Option<u8>,
) -> AsyncTask<Result<Vec<Branch>, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let repos_handler = inner.repos(&owner, &repo);
        let mut request = repos_handler.list_branches();
        
        if let Some(p) = page {
            request = request.page(p);
        }
        
        if let Some(pp) = per_page {
            request = request.per_page(pp);
        }
        
        let branches = request
            .send()
            .await
            .map_err(GitHubError::from)?
            .items;
        
        Ok(branches)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_list_branches_signature() {
        // Verify function signature compiles
    }
}
