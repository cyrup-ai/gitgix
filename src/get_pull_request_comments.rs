//! GitHub Pull Request comments listing operation.

use crate::async_task::{AsyncStream, EmitterBuilder};
use crate::github::error::GitHubError;
use octocrab::Page;
use std::sync::Arc;

/// Stream PR review comments.
pub fn get_pull_request_comments(
    inner: Arc<octocrab::Octocrab>,
    owner: impl Into<String>,
    repo: impl Into<String>,
    pr_number: u64,
) -> AsyncStream<Result<octocrab::models::pulls::ReviewComment, GitHubError>> {
    let (owner, repo) = (owner.into(), repo.into());

    let builder = EmitterBuilder::new(Box::new(move || {
        Box::pin(async move {
            let mut comments = Vec::new();
            let mut page: Page<octocrab::models::pulls::ReviewComment> = inner
                .pulls(&owner, &repo)
                .list_review_comments(pr_number)
                .per_page(100)
                .send()
                .await
                .map_err(GitHubError::from)?;

            comments.extend(page.items);
            while let Some(next) = inner
                .get_page::<octocrab::models::pulls::ReviewComment>(&page.next)
                .await?
            {
                page = next;
                comments.extend(page.items);
            }
            Ok(comments)
        })
    }));
    builder.emit(|v| v, |_| {})
}
