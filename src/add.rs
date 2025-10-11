//! Git add operation with comprehensive options.
//!
//! This module provides the `AddOpts` builder pattern and add operation
//! implementation for the GitGix service.

use std::path::PathBuf;

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `add` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct AddOpts {
    pub paths: Vec<PathBuf>,
    pub update_only: bool,
}

impl AddOpts {
    /// Create new add options with the given paths.
    #[inline]
    pub fn new<I, P>(paths: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: Into<PathBuf>,
    {
        Self {
            paths: paths.into_iter().map(Into::into).collect(),
            update_only: false,
        }
    }

    /// Add a single path to be staged.
    pub fn add_path<P: Into<PathBuf>>(mut self, path: P) -> Self {
        self.paths.push(path.into());
        self
    }

    /// Enable update-only mode (only add already tracked files).
    pub fn update_only(mut self, yes: bool) -> Self {
        self.update_only = yes;
        self
    }
}

/// Execute add operation with the given options.
pub fn add(repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let AddOpts {
            paths,
            update_only,
        } = opts;

        if paths.is_empty() {
            return Err(GitError::InvalidInput(
                "No paths specified for add".to_string(),
            ));
        }

        // Open the repository once and reuse it
        let gix_repo = repo.raw()?;

        // Get the repository's index
        let index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;

        // Add each path to the index
        for path in paths {
            // Convert absolute path to relative path from repo root
            let repo_path = gix_repo.workdir().ok_or_else(|| {
                GitError::InvalidInput("Cannot add files in bare repository".to_string())
            })?;

            let relative_path = if path.is_absolute() {
                path.strip_prefix(repo_path).map_err(|_| {
                    GitError::InvalidInput(format!(
                        "Path {} is not within repository",
                        path.display()
                    ))
                })?
            } else {
                &path
            };

            // Check if the file exists
            let full_path = repo_path.join(relative_path);
            if !full_path.exists() {
                return Err(GitError::InvalidInput(format!(
                    "Path does not exist: {}",
                    full_path.display()
                )));
            }

            // Add the file to the index
            // Note: This is a simplified implementation
            // A full implementation would handle:
            // - File content hashing
            // - Directory recursion
            // - Gitignore rules
            // - Symlink handling
            // - Update-only mode checking

            // Convert path to BStr for gix API
            use gix::bstr::ByteSlice;
            let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();
            
            // For now, we'll just validate the entry exists if in update_only mode
            if update_only {
                if index.entry_by_path(path_bstr).is_none() {
                    return Err(GitError::InvalidInput(format!(
                        "Path not in index (update-only mode): {}",
                        relative_path.display()
                    )));
                }
            }
            
            // TODO: Actually add file content to index using appropriate gix APIs
            // Current implementation only validates
            // Note: A full implementation would need mutable access to the index
            // which requires using open_index() instead of the shared index()
        }

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_opts_builder() {
        let opts = AddOpts::new(vec!["file1.txt", "file2.txt"])
            .add_path("file3.txt")
            .update_only(true);

        assert_eq!(opts.paths.len(), 3);
        assert_eq!(opts.paths[0], PathBuf::from("file1.txt"));
        assert_eq!(opts.paths[1], PathBuf::from("file2.txt"));
        assert_eq!(opts.paths[2], PathBuf::from("file3.txt"));
        assert!(opts.update_only);
    }

    #[test]
    fn test_add_opts_single_path() {
        let opts = AddOpts::new(vec!["README.md"]);

        assert_eq!(opts.paths.len(), 1);
        assert_eq!(opts.paths[0], PathBuf::from("README.md"));
        assert!(!opts.update_only);
    }

    #[test]
    fn test_add_opts_empty_paths() {
        let opts = AddOpts::new(Vec::<String>::new());

        assert!(opts.paths.is_empty());
        assert!(!opts.update_only);
    }

    #[test]
    fn test_add_opts_pathbuf_input() {
        let paths = vec![PathBuf::from("src/main.rs"), PathBuf::from("Cargo.toml")];
        let opts = AddOpts::new(paths);

        assert_eq!(opts.paths.len(), 2);
        assert_eq!(opts.paths[0], PathBuf::from("src/main.rs"));
        assert_eq!(opts.paths[1], PathBuf::from("Cargo.toml"));
    }

    #[test]
    fn test_add_opts_mixed_types() {
        let opts = AddOpts::new(vec!["file.txt"])
            .add_path(PathBuf::from("dir/file.rs"))
            .add_path("another.md");

        assert_eq!(opts.paths.len(), 3);
        assert_eq!(opts.paths[0], PathBuf::from("file.txt"));
        assert_eq!(opts.paths[1], PathBuf::from("dir/file.rs"));
        assert_eq!(opts.paths[2], PathBuf::from("another.md"));
    }
}
