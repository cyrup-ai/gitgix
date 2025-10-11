//! Git log operation with comprehensive options.
//!
//! This module provides the `LogOpts` builder pattern and log operation
//! implementation for the GitGix service.

use std::path::PathBuf;

use chrono::{DateTime, Utc};

use crate::async_task::AsyncStream;
use crate::{CommitInfo, GitError, GitResult, RepoHandle, Signature};

/// Options for `log` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct LogOpts {
    pub max_count: Option<usize>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub path: Option<PathBuf>,
}

impl LogOpts {
    /// Create new log options.
    pub fn new() -> Self {
        Self {
            max_count: None,
            since: None,
            until: None,
            path: None,
        }
    }

    /// Set maximum number of commits to return.
    pub fn max_count(mut self, count: usize) -> Self {
        self.max_count = Some(count);
        self
    }

    /// Set start date filter (only commits after this date).
    pub fn since(mut self, since: DateTime<Utc>) -> Self {
        self.since = Some(since);
        self
    }

    /// Set end date filter (only commits before this date).
    pub fn until(mut self, until: DateTime<Utc>) -> Self {
        self.until = Some(until);
        self
    }

    /// Set path filter (only commits affecting this path).
    pub fn path<P: Into<PathBuf>>(mut self, path: P) -> Self {
        self.path = Some(path.into());
        self
    }
}

impl Default for LogOpts {
    fn default() -> Self {
        Self::new()
    }
}

/// Execute log operation with the given options, returning a stream of commits.
pub fn log(repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    AsyncStream::spawn(async move {
        let LogOpts {
            max_count,
            since,
            until,
            path,
        } = opts;

        // Create revision walker
        let mut rev_walk = match repo.raw().rev_walk([repo.raw().head_id()]) {
            Ok(walker) => walker,
            Err(e) => {
                // Send error and return
                return vec![Err(GitError::Gix(e.into()))];
            }
        };

        // Apply filters
        if let Some(max) = max_count {
            // Note: gix doesn't have a direct take() method on rev_walk
            // We'll handle this in the collection phase
        }

        // Collect commits
        let mut commits = Vec::new();
        let mut count = 0;

        for commit_result in rev_walk {
            // Check max_count limit
            if let Some(max) = max_count {
                if count >= max {
                    break;
                }
            }

            match commit_result {
                Ok(commit_id) => {
                    match repo
                        .raw()
                        .find_object(commit_id)
                        .and_then(|obj| obj.into_commit())
                    {
                        Ok(commit) => {
                            let commit_time = DateTime::<Utc>::from(commit.time());

                            // Apply time filters
                            if let Some(since_time) = since {
                                if commit_time < since_time {
                                    continue;
                                }
                            }

                            if let Some(until_time) = until {
                                if commit_time > until_time {
                                    continue;
                                }
                            }

                            // TODO: Apply path filter
                            // Path filtering would require checking if the commit affects the given path
                            // This is complex and would require comparing trees between commits

                            let info = CommitInfo {
                                id: commit_id,
                                author: Signature::from(commit.author()),
                                summary: commit
                                    .message()
                                    .and_then(|msg| msg.summary())
                                    .unwrap_or("".into())
                                    .to_string(),
                                time: commit_time,
                            };

                            commits.push(Ok(info));
                            count += 1;
                        }
                        Err(e) => {
                            commits.push(Err(GitError::Gix(e.into())));
                        }
                    }
                }
                Err(e) => {
                    commits.push(Err(GitError::Gix(e.into())));
                }
            }
        }

        commits
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_opts_builder() {
        let since_time = DateTime::parse_from_rfc3339("2024-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let until_time = DateTime::parse_from_rfc3339("2024-12-31T23:59:59Z")
            .unwrap()
            .with_timezone(&Utc);

        let opts = LogOpts::new()
            .max_count(100)
            .since(since_time)
            .until(until_time)
            .path("src/main.rs");

        assert_eq!(opts.max_count, Some(100));
        assert_eq!(opts.since, Some(since_time));
        assert_eq!(opts.until, Some(until_time));
        assert_eq!(opts.path, Some(PathBuf::from("src/main.rs")));
    }

    #[test]
    fn test_log_opts_default() {
        let opts = LogOpts::default();

        assert_eq!(opts.max_count, None);
        assert_eq!(opts.since, None);
        assert_eq!(opts.until, None);
        assert_eq!(opts.path, None);
    }

    #[test]
    fn test_log_opts_partial() {
        let opts = LogOpts::new().max_count(50);

        assert_eq!(opts.max_count, Some(50));
        assert_eq!(opts.since, None);
        assert_eq!(opts.until, None);
        assert_eq!(opts.path, None);
    }

    #[test]
    fn test_log_opts_chaining() {
        let opts = LogOpts::new().max_count(10).path("README.md").max_count(20); // Should override previous max_count

        assert_eq!(opts.max_count, Some(20));
        assert_eq!(opts.path, Some(PathBuf::from("README.md")));
    }

    #[test]
    fn test_log_opts_with_pathbuf() {
        let path = PathBuf::from("src/lib.rs");
        let opts = LogOpts::new().path(path.clone());

        assert_eq!(opts.path, Some(path));
    }
}
