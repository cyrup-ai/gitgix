//! GitHub Issues listing operation.

use crate::github::{client::GitHubClient, error::GitHubError};
use crate::runtime::{AsyncStream, EmitterBuilder};
use octocrab::models::issues::Issue;
use octocrab::models::IssueState;
use octocrab::{params, Page};

/// List issues with optional filters. Uses a stream because the result can be large.
#[allow(clippy::too_many_arguments)]
pub fn list_issues(
    client: GitHubClient,
    owner: impl Into<String>,
    repo: impl Into<String>,
    state: Option<IssueState>,
    labels: Option<Vec<String>>,
    sort: Option<String>,
    direction: Option<String>,
    since: Option<String>,
    page: Option<u32>,
    per_page: Option<u8>,
) -> AsyncStream<Result<Issue, GitHubError>> {
    let inner = client.raw().clone();
    let owner = owner.into();
    let repo = repo.into();
    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            let mut issues = Vec::new();
            let issues_handler = inner.issues(&owner, &repo);
            let mut req = issues_handler.list();

            if let Some(state) = state {
                let param_state = match state {
                    IssueState::Open => params::State::Open,
                    IssueState::Closed => params::State::Closed,
                    _ => params::State::All,
                };
                req = req.state(param_state);
            }
            if let Some(labels) = &labels {
                req = req.labels(labels);
            }
            if let Some(sort) = &sort {
                let sort_param = match sort.as_str() {
                    "created" => params::issues::Sort::Created,
                    "updated" => params::issues::Sort::Updated,
                    "comments" => params::issues::Sort::Comments,
                    _ => params::issues::Sort::Created,
                };
                req = req.sort(sort_param);
            }
            if let Some(direction) = &direction {
                let dir_param = match direction.as_str() {
                    "asc" => params::Direction::Ascending,
                    "desc" => params::Direction::Descending,
                    _ => params::Direction::Descending,
                };
                req = req.direction(dir_param);
            }
            if let Some(since) = &since {
                // Parse the string to DateTime
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(since) {
                    req = req.since(dt.with_timezone(&chrono::Utc));
                }
            }
            if let Some(page) = page {
                req = req.page(page);
            }
            if let Some(per_page) = per_page {
                req = req.per_page(per_page);
            }

            let mut page_res: Page<Issue> = req.send().await.map_err(GitHubError::from)?;
            issues.extend(page_res.items);

            while let Some(next_page) = inner.get_page::<Issue>(&page_res.next).await? {
                page_res = next_page;
                issues.extend(page_res.items);
            }
            Ok(issues)
        })
    }));
    builder.emit(|v| v, |_| {})
}
