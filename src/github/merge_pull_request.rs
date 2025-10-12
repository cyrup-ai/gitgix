//! GitHub Pull Request merge operation.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;

/// Merge a pull request.
pub fn merge_pull_request(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pull_number: u64,
    commit_title: Option<String>,
    commit_message: Option<String>,
    sha: Option<String>,
    merge_method: Option<String>, // "merge", "squash", or "rebase"
) -> AsyncTask<Result<serde_json::Value, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();
    
    spawn_task(async move {
        // Build the request body
        let mut body = serde_json::json!({});
        
        if let Some(title) = commit_title {
            body["commit_title"] = serde_json::json!(title);
        }
        if let Some(message) = commit_message {
            body["commit_message"] = serde_json::json!(message);
        }
        if let Some(sha_val) = sha {
            body["sha"] = serde_json::json!(sha_val);
        }
        if let Some(method) = merge_method {
            body["merge_method"] = serde_json::json!(method);
        }
        
        let url = format!("/repos/{}/{}/pulls/{}/merge", owner, repo, pull_number);
        
        let result: serde_json::Value = inner
            .put(url, Some(&body))
            .await
            .map_err(GitHubError::from)?;
        
        Ok(result)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_merge_pull_request_structure() {
        // Test that the function signature compiles
        // Actual API test would require a token and test repo
    }
}
