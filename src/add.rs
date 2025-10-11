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
        let AddOpts { paths, update_only } = opts;

        if paths.is_empty() {
            return Err(GitError::InvalidInput("No paths specified for add".to_string()));
        }
        
        // Open MUTABLE index
        let mut index = repo.raw().open_index().map_err(|e| GitError::Gix(e.into()))?;

        // Get repo path for path validation
        let gix_repo = repo.raw();
        let repo_path = gix_repo.workdir()
            .ok_or_else(|| GitError::InvalidInput("Cannot add files in bare repository".to_string()))?;

        for path in paths {
            // Convert to relative path
            let relative_path = if path.is_absolute() {
                path.strip_prefix(repo_path).map_err(|_| {
                    GitError::InvalidInput(format!("Path {} is not within repository", path.display()))
                })?
            } else {
                &path
            };

            let full_path = repo_path.join(relative_path);
            
            // Validate file exists
            if !full_path.exists() {
                return Err(GitError::InvalidInput(format!("Path does not exist: {}", full_path.display())));
            }

            // Check if file (not directory)
            if !full_path.is_file() {
                return Err(GitError::InvalidInput(format!("Path is not a file: {}", full_path.display())));
            }

            // Convert path to BStr for gix API
            use gix::bstr::ByteSlice;
            let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();

            // Handle update_only mode
            if update_only && index.entry_by_path(path_bstr).is_none() {
                return Err(GitError::InvalidInput(format!(
                    "Path not in index (update-only mode): {}", relative_path.display()
                )));
            }

            // Read file contents
            let contents = std::fs::read(&full_path)?;

            // Write blob to ODB
            let blob_id = repo.raw()
                .write_blob(&contents)
                .map_err(|e| GitError::Gix(e.into()))?
                .detach();

            // Get metadata
            let metadata = gix::index::fs::Metadata::from_path_no_follow(&full_path)?;

            // Determine mode
            use gix::index::entry::Mode;
            let mode = if metadata.is_executable() {
                Mode::FILE_EXECUTABLE
            } else {
                Mode::FILE
            };

            // Create stat
            use gix::index::entry::Stat;
            let stat = Stat::from_fs(&metadata)
                .map_err(|e| GitError::InvalidInput(format!("Failed to create stat: {}", e)))?;

            // Add to index
            use gix::index::entry::Flags;
            index.dangerously_push_entry(stat, blob_id, Flags::empty(), mode, path_bstr);
        }

        // CRITICAL: Sort entries to maintain invariants
        index.sort_entries();

        // Write index to disk
        let index_path = repo.raw().index_path();
        let mut file = std::fs::File::create(&index_path)?;
        
        use gix::index::write::Options;
        index.write_to(&mut file, Options::default())
            .map_err(|e| GitError::Gix(e.into()))?;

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
