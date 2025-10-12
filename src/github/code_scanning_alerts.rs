//! GitHub code scanning alerts operations.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;

/// Get a specific code scanning alert.
pub fn get_code_scanning_alert(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    alert_number: u64,
) -> AsyncTask<Result<serde_json::Value, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let url = format!("/repos/{}/{}/code-scanning/alerts/{}", owner, repo, alert_number);
        let result: serde_json::Value = inner.get(url, None::<&()>).await.map_err(GitHubError::from)?;
        Ok(result)
    })
}

/// List code scanning alerts for a repository.
pub fn list_code_scanning_alerts(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    state: Option<String>,
    ref_name: Option<String>,
    tool_name: Option<String>,
    severity: Option<String>,
) -> AsyncTask<Result<Vec<serde_json::Value>, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let mut url = format!("/repos/{}/{}/code-scanning/alerts", owner, repo);
        let mut params = vec![];
        
        if let Some(s) = state {
            params.push(format!("state={}", s));
        }
        if let Some(r) = ref_name {
            params.push(format!("ref={}", r));
        }
        if let Some(t) = tool_name {
            params.push(format!("tool_name={}", t));
        }
        if let Some(sev) = severity {
            params.push(format!("severity={}", sev));
        }
        
        if !params.is_empty() {
            url.push_str(&format!("?{}", params.join("&")));
        }
        
        let results: Vec<serde_json::Value> = inner.get(url, None::<&()>).await.map_err(GitHubError::from)?;
        Ok(results)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_code_scanning_alerts_signature() {
        // Verify function compiles
    }
}
