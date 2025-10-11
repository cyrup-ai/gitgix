//! Git branch operation with comprehensive options.
//!
//! This module provides the `BranchOpts` builder pattern and branch operation
//! implementation for the GitGix service.

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};
use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use gix::refs::{FullName, Target};
use std::borrow::Cow;
use std::io::Write;

/// Options for `branch` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct BranchOpts {
    pub name: String,
    pub start_point: Option<String>,
    pub force: bool,
    pub checkout: bool,
    pub track: bool,
}

impl BranchOpts {
    /// Create new branch options with the given name.
    #[inline]
    pub fn new<S: Into<String>>(name: S) -> Self {
        Self {
            name: name.into(),
            start_point: None,
            force: false,
            checkout: false,
            track: false,
        }
    }

    /// Set the start point (commit, branch, or tag) for the new branch.
    pub fn start_point<S: Into<String>>(mut self, sp: S) -> Self {
        self.start_point = Some(sp.into());
        self
    }

    /// Enable force mode (overwrite existing branch).
    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }

    /// Checkout the branch after creation.
    pub fn checkout(mut self, yes: bool) -> Self {
        self.checkout = yes;
        self
    }

    /// Set up tracking relationship with upstream branch.
    pub fn track(mut self, yes: bool) -> Self {
        self.track = yes;
        self
    }
}

/// Parse remote branch specification into (remote_name, branch_name)
///
/// Handles formats:
/// - "refs/remotes/origin/main" -> Some(("origin", "main"))
/// - "origin/feature" -> Some(("origin", "feature"))
/// - "main" -> None (local branch)
fn parse_remote_branch(spec: &str) -> Option<(String, String)> {
    // Handle full remote ref: refs/remotes/<remote>/<branch>
    if let Some(stripped) = spec.strip_prefix("refs/remotes/") {
        let parts: Vec<&str> = stripped.splitn(2, '/').collect();
        if parts.len() == 2 {
            return Some((parts[0].to_string(), parts[1].to_string()));
        }
    }

    // Handle short form: <remote>/<branch>
    // Exclude refs/* to avoid matching local refs
    if !spec.starts_with("refs/") && spec.contains('/') {
        let parts: Vec<&str> = spec.splitn(2, '/').collect();
        if parts.len() == 2 {
            return Some((parts[0].to_string(), parts[1].to_string()));
        }
    }

    None
}

/// Execute branch operation with the given options.
pub fn branch(repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
    let mut repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let BranchOpts {
            name,
            start_point,
            force,
            checkout,
            track,
        } = opts;

        // Validate branch name
        if name.trim().is_empty() {
            return Err(GitError::InvalidInput(
                "Branch name cannot be empty".to_string(),
            ));
        }

        // Resolve start point (default to HEAD if not specified)
        let start_point = start_point.unwrap_or_else(|| "HEAD".to_string());

        use gix::bstr::ByteSlice;
        let parsed = repo.rev_parse(start_point.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
        })?;

        let target_id = parsed.single().ok_or_else(|| {
            GitError::InvalidInput(format!("Ambiguous start point: {}", start_point))
        })?;

        // Check if branch already exists
        let branch_ref = format!("refs/heads/{}", name);
        let branch_exists = repo.find_reference(&branch_ref).is_ok();

        if branch_exists && !force {
            return Err(GitError::InvalidInput(format!(
                "Branch '{}' already exists. Use force=true to overwrite.",
                name
            )));
        }

        // Create or update the branch reference using high-level API
        let constraint = if branch_exists {
            gix::refs::transaction::PreviousValue::Any
        } else {
            gix::refs::transaction::PreviousValue::MustNotExist
        };

        let message = if branch_exists {
            format!("branch: Reset to {}", start_point)
        } else {
            format!("branch: Created from {}", start_point)
        };

        repo.reference(
            branch_ref.as_str(),
            target_id,
            constraint,
            message,
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Handle track option
        if track {
            if let Some((remote_name, remote_branch)) = parse_remote_branch(&start_point) {
                // Get mutable config snapshot
                let mut config = repo.config_snapshot_mut();

                // Create branch section with branch name as subsection
                use gix::bstr::ByteSlice;
                use gix::config::parse::section::ValueName;
                
                let mut section = config
                    .new_section("branch", Some(Cow::Owned(name.clone().into())))
                    .map_err(|e| GitError::Gix(Box::new(e)))?;

                // Set branch.<name>.remote = <remote_name>
                let remote_key = ValueName::try_from("remote")
                    .map_err(|e| GitError::Gix(Box::new(e)))?;
                section.push(remote_key, Some(remote_name.as_bytes().as_bstr()));

                // Set branch.<name>.merge = refs/heads/<remote_branch>
                let merge_key = ValueName::try_from("merge")
                    .map_err(|e| GitError::Gix(Box::new(e)))?;
                let merge_ref = format!("refs/heads/{}", remote_branch);
                section.push(merge_key, Some(merge_ref.as_bytes().as_bstr()));

                // Write config to .git/config file
                let config_path = config
                    .meta()
                    .path
                    .as_deref()
                    .ok_or_else(|| {
                        GitError::InvalidInput("No config file path available".to_string())
                    })?;

                let mut config_file = std::fs::OpenOptions::new()
                    .write(true)
                    .truncate(true)
                    .open(config_path)
                    .map_err(GitError::Io)?;

                config_file
                    .write_all(config.detect_newline_style())
                    .map_err(GitError::Io)?;

                config
                    .write_to_filter(&mut config_file, |s| {
                        s.meta().source == gix::config::Source::Local
                    })
                    .map_err(|e| GitError::Gix(Box::new(e)))?;

                // Commit changes to repository instance
                config.commit().map_err(|e| GitError::Gix(Box::new(e)))?;
            }
        }

        // Handle checkout option
        if checkout {
            // Validate not a bare repository
            if repo.worktree().is_none() {
                return Err(GitError::InvalidInput(
                    "Cannot checkout branch in bare repository".to_string(),
                ));
            }

            // Update HEAD to point symbolically to new branch
            let head: FullName = "HEAD"
                .try_into()
                .map_err(|e| GitError::Gix(Box::new(e)))?;
            let branch_full: FullName = branch_ref
                .as_str()
                .try_into()
                .map_err(|e| GitError::Gix(Box::new(e)))?;

            repo.edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        mode: RefLog::AndReference,
                        force_create_reflog: false,
                        message: format!("checkout: moving to {}", name).into(),
                    },
                    expected: PreviousValue::Any,
                    new: Target::Symbolic(branch_full),
                },
                name: head,
                deref: false,
            })
            .map_err(|e| GitError::Gix(e.into()))?;
        }

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_branch_opts_builder() {
        let opts = BranchOpts::new("feature/new-feature")
            .start_point("main")
            .force(true)
            .checkout(true)
            .track(true);

        assert_eq!(opts.name, "feature/new-feature");
        assert_eq!(opts.start_point, Some("main".to_string()));
        assert!(opts.force);
        assert!(opts.checkout);
        assert!(opts.track);
    }

    #[test]
    fn test_branch_opts_default() {
        let opts = BranchOpts::new("develop");

        assert_eq!(opts.name, "develop");
        assert_eq!(opts.start_point, None);
        assert!(!opts.force);
        assert!(!opts.checkout);
        assert!(!opts.track);
    }

    #[test]
    fn test_branch_opts_with_commit_hash() {
        let opts = BranchOpts::new("hotfix/bug-123")
            .start_point("abc123def456")
            .force(false);

        assert_eq!(opts.name, "hotfix/bug-123");
        assert_eq!(opts.start_point, Some("abc123def456".to_string()));
        assert!(!opts.force);
    }

    #[test]
    fn test_branch_opts_with_tag() {
        let opts = BranchOpts::new("release/v1.0.0")
            .start_point("v0.9.0")
            .checkout(true);

        assert_eq!(opts.name, "release/v1.0.0");
        assert_eq!(opts.start_point, Some("v0.9.0".to_string()));
        assert!(opts.checkout);
    }

    #[test]
    fn test_branch_opts_chaining() {
        let opts = BranchOpts::new("test-branch")
            .force(false)
            .checkout(false)
            .track(false);

        assert_eq!(opts.name, "test-branch");
        assert!(!opts.force);
        assert!(!opts.checkout);
        assert!(!opts.track);
    }

    #[test]
    fn test_branch_opts_complex_name() {
        let opts = BranchOpts::new("feature/user-auth/oauth2-integration");

        assert_eq!(opts.name, "feature/user-auth/oauth2-integration");
    }
}
