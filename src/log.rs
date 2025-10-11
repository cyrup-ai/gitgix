//! Git log operation with comprehensive options.
//!
//! This module provides the `LogOpts` builder pattern and log operation
//! implementation for the GitGix service.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use tokio::sync::mpsc;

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
    let (tx, rx) = mpsc::unbounded_channel();

    tokio::task::spawn_blocking(move || {
        let LogOpts {
            max_count,
            since,
            until,
            path: _,  // TODO: path filtering not yet implemented
        } = opts;

        // Extract repo once
        let gix_repo = match repo.raw() {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(Err(e));
                return;
            }
        };

        // Create revision walker
        let head_id = match gix_repo.head_id() {
            Ok(id) => id,
            Err(e) => {
                let _ = tx.send(Err(GitError::Gix(Box::new(e))));
                return;
            }
        };
        let rev_walk = match gix_repo.rev_walk([head_id.detach()]).all() {
            Ok(walker) => walker,
            Err(e) => {
                let _ = tx.send(Err(GitError::Gix(e.into())));
                return;
            }
        };

        let mut count = 0;

        // Stream commits one at a time
        for commit_result in rev_walk {
            // Check max_count limit
            if let Some(max) = max_count {
                if count >= max {
                    break;
                }
            }

            match commit_result {
                Ok(info) => {
                    match gix_repo
                        .find_object(info.id)
                        .and_then(|obj| Ok(obj.into_commit()))
                    {
                        Ok(commit) => {
                            let commit_time = match commit.time() {
                                Ok(time) => {
                                    use chrono::TimeZone;
                                    Utc.timestamp_opt(time.seconds, 0).single().unwrap_or_else(Utc::now)
                                }
                                Err(_) => continue,
                            };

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

                            let author_sig = match commit.author() {
                                Ok(sig) => sig,
                                Err(_) => continue,
                            };

                            let author_owned = match author_sig.to_owned() {
                                Ok(sig) => sig,
                                Err(_) => continue,
                            };

                            use gix::bstr::ByteSlice;
                            let commit_info = CommitInfo {
                                id: info.id,
                                author: Signature::from(author_owned),
                                summary: commit
                                    .message()
                                    .map(|msg| msg.summary().as_bstr().to_string())
                                    .unwrap_or_default(),
                                time: commit_time,
                            };

                            // Send to stream - if receiver dropped, stop
                            if tx.send(Ok(commit_info)).is_err() {
                                break;
                            }
                            count += 1;
                        }
                        Err(e) => {
                            let _ = tx.send(Err(GitError::Gix(e.into())));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(GitError::Gix(e.into())));
                }
            }
        }
    });

    AsyncStream::new(rx)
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
