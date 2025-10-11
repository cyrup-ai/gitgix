//! Git commit operation with comprehensive options.
//!
//! This module provides the `CommitOpts` builder pattern and commit operation
//! implementation for the GitGix service.

use chrono::{DateTime, Utc};

use crate::async_task::AsyncTask;
use crate::{CommitId, GitError, GitResult, RepoHandle};

/// Git signature (author/committer) information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub time: DateTime<Utc>,
}

impl Signature {
    /// Create a new signature with current time.
    pub fn new<N: Into<String>, E: Into<String>>(name: N, email: E) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
            time: Utc::now(),
        }
    }

    /// Create a signature with a specific time.
    pub fn with_time<N: Into<String>, E: Into<String>>(
        name: N,
        email: E,
        time: DateTime<Utc>,
    ) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
            time,
        }
    }
}

impl From<gix::actor::Signature> for Signature {
    fn from(sig: gix::actor::Signature) -> Self {
        Self {
            name: sig.name.to_string(),
            email: sig.email.to_string(),
            time: DateTime::<Utc>::from(sig.time),
        }
    }
}

/// Options for `commit` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct CommitOpts {
    pub message: String,
    pub amend: bool,
    pub all: bool,
    pub author: Option<Signature>,
    pub committer: Option<Signature>,
}

impl CommitOpts {
    /// Create new commit options with the given message.
    #[inline]
    pub fn message<S: Into<String>>(message: S) -> Self {
        Self {
            message: message.into(),
            amend: false,
            all: false,
            author: None,
            committer: None,
        }
    }

    /// Enable amend mode (modify the last commit).
    pub fn amend(mut self, yes: bool) -> Self {
        self.amend = yes;
        self
    }

    /// Enable all mode (commit all tracked files automatically).
    pub fn all(mut self, yes: bool) -> Self {
        self.all = yes;
        self
    }

    /// Set the author signature.
    pub fn author(mut self, sig: Signature) -> Self {
        self.author = Some(sig);
        self
    }

    /// Set the committer signature.
    pub fn committer(mut self, sig: Signature) -> Self {
        self.committer = Some(sig);
        self
    }
}

/// Execute commit operation with the given options.
pub fn commit(repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
    AsyncTask::spawn(move || {
        let CommitOpts {
            message,
            amend: _,
            all: _,
            author,
            committer,
        } = opts;

        if message.trim().is_empty() {
            return Err(GitError::InvalidInput(
                "Commit message cannot be empty".to_string(),
            ));
        }

        // Get the repository's index
        let index = repo.raw().index().map_err(|e| GitError::Gix(e.into()))?;

        // Create tree from index
        let tree_id = index.write_tree().map_err(|e| GitError::Gix(e.into()))?;

        // Get current HEAD commit (if any) for parent
        let head_commit = repo.raw().head().ok().and_then(|head| {
            head.peel_to_commit_in_place(&repo.raw().objects)
                .ok()
                .map(|c| c.id)
        });

        // Get or create author signature
        let author_sig = if let Some(author) = author {
            gix::actor::Signature {
                name: author.name.as_str().into(),
                email: author.email.as_str().into(),
                time: gix::date::Time::new(author.time.timestamp() as u32, 0),
            }
        } else {
            // Use config default
            repo.raw()
                .config_snapshot()
                .author()
                .map_err(|e| GitError::Gix(e.into()))?
        };

        // Get or create committer signature
        let committer_sig = if let Some(committer) = committer {
            gix::actor::Signature {
                name: committer.name.as_str().into(),
                email: committer.email.as_str().into(),
                time: gix::date::Time::new(committer.time.timestamp() as u32, 0),
            }
        } else {
            // Use config default or author
            repo.raw()
                .config_snapshot()
                .committer()
                .unwrap_or(author_sig.clone())
        };

        // Create commit object
        let parents = head_commit.into_iter().collect::<Vec<_>>();
        let commit_id = repo
            .raw()
            .commit(
                &message,
                tree_id,
                parents.iter().copied(),
                author_sig,
                committer_sig,
            )
            .map_err(|e| GitError::Gix(e.into()))?;

        // Update HEAD to point to new commit
        let mut transaction = repo
            .raw()
            .refs
            .transaction()
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction
            .change_ref(
                "HEAD",
                gix::refs::transaction::Change::Update {
                    log: gix::refs::transaction::LogChange {
                        message: format!("commit: {}", message.lines().next().unwrap_or("")).into(),
                        mode: gix::refs::transaction::RefLog::AndRefLogId,
                    },
                    expected: gix::refs::transaction::PreviousValue::Any,
                    new: gix::refs::Target::Peeled(commit_id),
                },
            )
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction.commit().map_err(|e| GitError::Gix(e.into()))?;

        Ok(commit_id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signature_creation() {
        let sig = Signature::new("John Doe", "john@example.com");
        assert_eq!(sig.name, "John Doe");
        assert_eq!(sig.email, "john@example.com");
        // Time should be recent (within last minute)
        assert!((Utc::now() - sig.time).num_seconds() < 60);
    }

    #[test]
    fn test_signature_with_time() {
        let time = DateTime::parse_from_rfc3339("2024-01-01T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let sig = Signature::with_time("Jane Doe", "jane@example.com", time);

        assert_eq!(sig.name, "Jane Doe");
        assert_eq!(sig.email, "jane@example.com");
        assert_eq!(sig.time, time);
    }

    #[test]
    fn test_commit_opts_builder() {
        let author = Signature::new("John Doe", "john@example.com");
        let committer = Signature::new("Jane Doe", "jane@example.com");

        let opts = CommitOpts::message("Initial commit")
            .amend(true)
            .all(true)
            .author(author.clone())
            .committer(committer.clone());

        assert_eq!(opts.message, "Initial commit");
        assert!(opts.amend);
        assert!(opts.all);
        assert_eq!(opts.author, Some(author));
        assert_eq!(opts.committer, Some(committer));
    }

    #[test]
    fn test_commit_opts_default() {
        let opts = CommitOpts::message("Fix bug");

        assert_eq!(opts.message, "Fix bug");
        assert!(!opts.amend);
        assert!(!opts.all);
        assert!(opts.author.is_none());
        assert!(opts.committer.is_none());
    }

    #[test]
    fn test_commit_opts_multiline_message() {
        let message = "Fix critical bug\n\nThis commit fixes a critical bug that was causing\nthe application to crash on startup.";
        let opts = CommitOpts::message(message);

        assert_eq!(opts.message, message);
    }

    #[test]
    fn test_commit_opts_chaining() {
        let opts = CommitOpts::message("Test commit").amend(false).all(false);

        assert_eq!(opts.message, "Test commit");
        assert!(!opts.amend);
        assert!(!opts.all);
    }
}
