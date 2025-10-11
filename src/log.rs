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
    let repo = repo.clone_inner();

    tokio::task::spawn_blocking(move || {
        let LogOpts {
            max_count,
            since,
            until,
            path,
        } = opts;

        // Normalize path if provided
        let normalized_path = if let Some(ref p) = path {
            Some(match normalize_path(&repo, p) {
                Ok(normalized) => normalized,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            })
        } else {
            None
        };

        // Create revision walker
        let head_id = match repo.head_id() {
            Ok(id) => id,
            Err(e) => {
                let _ = tx.send(Err(GitError::Gix(Box::new(e))));
                return;
            }
        };
        let rev_walk = match repo.rev_walk([head_id.detach()]).all() {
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
                    match repo
                        .find_object(info.id)
                        .map(|obj| obj.into_commit())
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

                            // Apply path filter
                            if let Some(ref filter_path) = normalized_path {
                                match commit_touches_path(&repo, &commit, filter_path) {
                                    Ok(true) => {
                                        // Path matches, include this commit
                                    }
                                    Ok(false) => {
                                        // Path doesn't match, skip this commit
                                        continue;
                                    }
                                    Err(e) => {
                                        // Error checking path, send error and continue
                                        let _ = tx.send(Err(e));
                                        continue;
                                    }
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

/// Normalize path to repo-relative format
fn normalize_path(repo: &gix::Repository, path: &std::path::Path) -> GitResult<PathBuf> {
    // Get repository workdir
    let workdir = repo.workdir()
        .ok_or_else(|| GitError::InvalidInput(
            "Cannot filter by path in bare repository".to_string()
        ))?;
    
    // Make path absolute if it's relative
    let absolute_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| GitError::InvalidInput(format!("Cannot get current directory: {}", e)))?
            .join(path)
    };
    
    // Convert to repo-relative
    let relative_path = absolute_path
        .strip_prefix(workdir)
        .map_err(|_| GitError::InvalidInput(
            format!("Path {} is not within repository", path.display())
        ))?;
    
    // Validate no escape attempts
    if relative_path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(GitError::InvalidInput(
            "Path cannot contain '..' components".to_string()
        ));
    }
    
    Ok(relative_path.to_path_buf())
}

/// Check if a change location matches the filter path
fn change_matches_path(change_location: &gix::bstr::BStr, filter_path: &std::path::Path) -> bool {
    // Convert Path to bytes for comparison
    let filter_str = match filter_path.to_str() {
        Some(s) => s,
        None => return false, // Invalid UTF-8, can't match
    };
    let filter_bytes = filter_str.as_bytes();
    
    // Exact file match
    if change_location == filter_bytes {
        return true;
    }
    
    // Directory prefix match
    // Handle both "dir" and "dir/" formats
    if filter_str.ends_with('/') {
        // Already has trailing slash: "src/"
        change_location.starts_with(filter_bytes)
    } else {
        // No trailing slash: "src" should match "src/file.rs" but not "src2/file.rs"
        change_location.starts_with(filter_bytes) && 
        change_location.len() > filter_bytes.len() &&
        change_location[filter_bytes.len()] == b'/'
    }
}

/// Check if a commit modifies the specified path
fn commit_touches_path(
    repo: &gix::Repository,
    commit: &gix::Commit,
    filter_path: &std::path::Path,
) -> GitResult<bool> {
    // Get commit's tree
    let commit_tree = commit.tree()
        .map_err(|e| GitError::Gix(Box::new(e)))?;
    
    // Get parent commits
    let parent_ids: Vec<_> = commit.parent_ids().collect();
    
    // Root commit (no parents) - check if path exists in tree
    if parent_ids.is_empty() {
        return Ok(commit_tree.lookup_entry_by_path(filter_path)
            .map_err(|e| GitError::Gix(Box::new(e)))?
            .is_some());
    }
    
    // Compare with each parent
    for parent_id in parent_ids {
        let parent_obj = repo.find_object(parent_id.detach())
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        let parent_commit = parent_obj.try_into_commit()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        let parent_tree = parent_commit.tree()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        
        // Diff commit tree against parent tree
        let mut touched = false;
        let mut diff_platform = commit_tree.changes()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        
        diff_platform.for_each_to_obtain_tree(&parent_tree, |change| {
            use gix::object::tree::diff::{Change, Action};
            
            let location = match change {
                Change::Addition { location, .. } => location,
                Change::Deletion { location, .. } => location,
                Change::Modification { location, .. } => location,
                Change::Rewrite { location, .. } => location,
            };
            
            if change_matches_path(location, filter_path) {
                touched = true;
                Ok::<Action, std::convert::Infallible>(Action::Cancel) // Early exit, we found a match
            } else {
                Ok::<Action, std::convert::Infallible>(Action::Continue)
            }
        }).map_err(|e| GitError::Gix(Box::new(e)))?;
        
        if touched {
            return Ok(true);
        }
    }
    
    Ok(false)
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
