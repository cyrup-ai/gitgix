//! GitHub Issues listing operation.

use crate::runtime::{AsyncStream, EmitterBuilder};
use crate::github::error::GitHubError;
use octocrab::models::issues::Issue;
use octocrab::models::IssueState;
use octocrab::Page;
use std::sync::Arc;

/// List issues with optional filters. Uses a stream because the result can be large.
#[allow(clippy::too_many_arguments)]
pub fn list_issues(
    inner: Arc<octocrab::Octocrab>,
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
    let owner = owner.into();
    let repo = repo.into();
    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            let mut issues = Vec::new();
            let mut req = inner.issues(&owner, &repo).list();

            if let Some(state) = state {
                req = req.state(state);
            }
            if let Some(labels) = &labels {
                req = req.labels(labels.clone());
            }
            if let Some(sort) = &sort {
                req = req.sort(sort);
            }
            if let Some(direction) = &direction {
                req = req.direction(direction);
            }
            if let Some(since) = &since {
                req = req.since(since);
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
