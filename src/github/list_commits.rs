//! GitHub repository commits listing operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::repos::RepoCommit;

/// List commits in a repository.
#[allow(clippy::too_many_arguments)]
pub fn list_commits(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    sha: Option<String>,
    path: Option<String>,
    author: Option<String>,
    since: Option<String>,
    until: Option<String>,
    page: Option<u32>,
    per_page: Option<u8>,
) -> AsyncTask<Result<Vec<RepoCommit>, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let repos_handler = inner.repos(&owner, &repo);
        let mut request = repos_handler.list_commits();
        
        if let Some(sha_val) = sha {
            request = request.sha(sha_val);
        }
        
        if let Some(path_val) = path {
            request = request.path(path_val);
        }
        
        if let Some(author_val) = author {
            request = request.author(author_val);
        }
        
        if let Some(since_val) = since {
            let dt = chrono::DateTime::parse_from_rfc3339(&since_val)
                .map_err(|e| GitHubError::InvalidInput(format!("Invalid since date '{}': {}", since_val, e)))?;
            request = request.since(dt.with_timezone(&chrono::Utc));
        }
        
        if let Some(until_val) = until {
            let dt = chrono::DateTime::parse_from_rfc3339(&until_val)
                .map_err(|e| GitHubError::InvalidInput(format!("Invalid until date '{}': {}", until_val, e)))?;
            request = request.until(dt.with_timezone(&chrono::Utc));
        }
        
        if let Some(p) = page {
            request = request.page(p);
        }
        
        if let Some(pp) = per_page {
            request = request.per_page(pp);
        }
        
        let commits = request
            .send()
            .await
            .map_err(GitHubError::from)?
            .items;
        
        Ok(commits)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_list_commits_signature() {
        // Verify function signature compiles with many params
    }
}
