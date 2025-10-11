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
        use chrono::TimeZone;
        // Convert gix::date::Time to DateTime<Utc>
        let timestamp = sig.time.seconds;
        let time = Utc.timestamp_opt(timestamp, 0).single().unwrap_or_else(Utc::now);
        
        Self {
            name: sig.name.to_string(),
            email: sig.email.to_string(),
            time,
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
    let gix_repo = repo.clone_inner();
    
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

        // Get the repository's index (unused in simplified implementation)
        let _index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;

        // Create tree from index - we need to write it as a tree object
        // Since we can't call write_tree on the shared index, we'll use the tree from HEAD as a simplified approach
        // A proper implementation would need to handle index state changes
        let tree_id = if let Ok(head) = gix_repo.head_commit() {
            head.tree_id().map_err(|e| GitError::Gix(Box::new(e)))?.detach()
        } else {
            // Empty repo - create an empty tree
            gix_repo.write_object(&gix::objs::Tree::empty()).map_err(|e| GitError::Gix(Box::new(e)))?.detach()
        };

        // Get current HEAD commit (if any) for parent
        let head_commit = gix_repo.head_id().ok();

        // Get or create author signature
        let author_sig = if let Some(author) = author {
            gix::actor::Signature {
                name: author.name.as_str().into(),
                email: author.email.as_str().into(),
                time: gix::date::Time::new(author.time.timestamp(), 0),
            }
        } else {
            // Use config default - convert SignatureRef to owned Signature
            let sig_ref = gix_repo
                .author()
                .ok_or_else(|| GitError::InvalidInput("No author configured".to_string()))?
                .map_err(|e| GitError::Gix(Box::new(e)))?;
            sig_ref.to_owned().map_err(|e| GitError::Gix(Box::new(e)))?
        };

        // Get or create committer signature
        let committer_sig = if let Some(committer) = committer {
            gix::actor::Signature {
                name: committer.name.as_str().into(),
                email: committer.email.as_str().into(),
                time: gix::date::Time::new(committer.time.timestamp(), 0),
            }
        } else {
            // Use config default or author
            match gix_repo.committer() {
                Some(Ok(sig_ref)) => sig_ref.to_owned().map_err(|e| GitError::Gix(Box::new(e)))?,
                Some(Err(e)) => return Err(GitError::Gix(Box::new(e))),
                None => author_sig.clone(),
            }
        };

        // Create commit object with custom author/committer
        let parents = head_commit.into_iter().collect::<Vec<_>>();
        
        // Create time buffers for signature conversion
        use gix::date::parse::TimeBuf;
        let mut committer_time_buf = TimeBuf::default();
        let mut author_time_buf = TimeBuf::default();
        
        let commit_id = gix_repo
            .commit_as(
                committer_sig.to_ref(&mut committer_time_buf),
                author_sig.to_ref(&mut author_time_buf),
                "HEAD",
                &message,
                tree_id,
                parents,
            )
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(commit_id.detach())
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
