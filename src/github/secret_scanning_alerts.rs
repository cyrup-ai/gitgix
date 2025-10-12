//! GitHub secret scanning alerts operations.

use crate::github::{client::GitHubClient, error::GitHubError, util::spawn_task};
use crate::runtime::AsyncTask;
use octocrab::models::repos::secret_scanning_alert::SecretScanningAlert;

/// Get a specific secret scanning alert.
pub fn get_secret_scanning_alert(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    alert_number: u32,
) -> AsyncTask<Result<SecretScanningAlert, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let result = inner
            .repos(&owner, &repo)
            .secrets_scanning()
            .get_alert(alert_number)
            .await
            .map_err(GitHubError::from)?;
        Ok(result)
    })
}

/// List secret scanning alerts for a repository.
pub fn list_secret_scanning_alerts(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    state: Option<String>,
    secret_type: Option<String>,
    resolution: Option<String>,
) -> AsyncTask<Result<Vec<SecretScanningAlert>, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();

    spawn_task(async move {
        let repos = inner.repos(&owner, &repo);
        let mut handler = repos.secrets_scanning();
        
        if let Some(s) = state {
            handler = handler.state(s);
        }
        if let Some(st) = secret_type {
            handler = handler.secret_type(st);
        }
        if let Some(r) = resolution {
            // Note: octocrab's resolution takes Vec<String>
            handler = handler.resolution(vec![r]);
        }
        
        let page = handler
            .get_alerts()
            .await
            .map_err(GitHubError::from)?;
        
        Ok(page.items)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_secret_scanning_alerts_signature() {
        // Verify function compiles with proper types
    }
}
