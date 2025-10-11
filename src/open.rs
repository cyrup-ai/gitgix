//! Git repository opening and discovery operations.
//!
//! This module provides functions for opening existing repositories and
//! discovering repositories from subdirectories for the GitGix service.

use std::path::{Path, PathBuf};

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Open an existing repository at the given path.
pub fn open_repo<P: AsRef<Path>>(path: P) -> AsyncTask<GitResult<RepoHandle>> {
    let path = path.as_ref().to_path_buf();

    AsyncTask::spawn(move || {
        if !path.exists() {
            return Err(GitError::InvalidInput(format!(
                "Path does not exist: {}",
                path.display()
            )));
        }

        // Try to open the repository to validate it, then extract the git dir path
        let repo = gix::open(&path).map_err(|e| {
            GitError::InvalidInput(format!(
                "Not a valid Git repository: {}: {}",
                path.display(),
                e
            ))
        })?;

        Ok(RepoHandle::new(repo))
    })
}

/// Discover a repository by searching upward from the given path.
///
/// This function will search from the given path upward through parent
/// directories until it finds a Git repository or reaches the filesystem root.
pub fn discover_repo<P: AsRef<Path>>(path: P) -> AsyncTask<GitResult<RepoHandle>> {
    let path = path.as_ref().to_path_buf();

    AsyncTask::spawn(move || {
        if !path.exists() {
            return Err(GitError::InvalidInput(format!(
                "Path does not exist: {}",
                path.display()
            )));
        }

        // Use gix::discover to find the repository
        let repo = gix::discover(&path).map_err(|e| {
            GitError::InvalidInput(format!(
                "No Git repository found in {} or any parent directory: {}",
                path.display(),
                e
            ))
        })?;

        Ok(RepoHandle::new(repo))
    })
}

/// Initialize a new repository at the given path.
pub fn init_repo<P: AsRef<Path>>(path: P) -> AsyncTask<GitResult<RepoHandle>> {
    let path = path.as_ref().to_path_buf();

    AsyncTask::spawn(move || {
        // Create the directory if it doesn't exist
        if !path.exists() {
            std::fs::create_dir_all(&path).map_err(|e| GitError::Io(e))?;
        }

        // Check if it's already a repository
        if gix::open(&path).is_ok() {
            return Err(GitError::InvalidInput(format!(
                "Directory is already a Git repository: {}",
                path.display()
            )));
        }

        // Initialize the repository
        let repo = gix::init(&path).map_err(GitError::from)?;

        Ok(RepoHandle::new(repo))
    })
}

/// Initialize a bare repository at the given path.
pub fn init_bare_repo<P: AsRef<Path>>(path: P) -> AsyncTask<GitResult<RepoHandle>> {
    let path = path.as_ref().to_path_buf();

    AsyncTask::spawn(move || {
        // Create the directory if it doesn't exist
        if !path.exists() {
            std::fs::create_dir_all(&path).map_err(|e| GitError::Io(e))?;
        }

        // Check if it's already a repository
        if gix::open(&path).is_ok() {
            return Err(GitError::InvalidInput(format!(
                "Directory is already a Git repository: {}",
                path.display()
            )));
        }

        // Initialize the bare repository
        let repo = gix::init_bare(&path).map_err(GitError::from)?;

        Ok(RepoHandle::new(repo))
    })
}

/// Check if a path contains a valid Git repository.
pub fn is_repository<P: AsRef<Path>>(path: P) -> bool {
    gix::open(path.as_ref()).is_ok()
}

/// Get repository information without opening the full repository.
pub fn probe_repository<P: AsRef<Path>>(path: P) -> GitResult<RepositoryInfo> {
    let path = path.as_ref();

    if !path.exists() {
        return Err(GitError::InvalidInput(format!(
            "Path does not exist: {}",
            path.display()
        )));
    }

    // Try to open just to check if it's a valid repository
    let repo = gix::open(path).map_err(|e| {
        GitError::InvalidInput(format!(
            "Not a valid Git repository: {}: {}",
            path.display(),
            e
        ))
    })?;

    Ok(RepositoryInfo {
        path: path.to_path_buf(),
        is_bare: repo.is_bare(),
        git_dir: repo.git_dir().to_path_buf(),
        work_dir: repo.workdir().map(|p| p.to_path_buf()),
    })
}

/// Basic repository information that can be obtained without full initialization.
#[derive(Debug, Clone)]
pub struct RepositoryInfo {
    /// The path where the repository was found.
    pub path: PathBuf,
    /// Whether this is a bare repository.
    pub is_bare: bool,
    /// Path to the .git directory.
    pub git_dir: PathBuf,
    /// Path to the working directory (None for bare repositories).
    pub work_dir: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_is_repository_false() {
        let temp_dir = TempDir::new().unwrap();
        assert!(!is_repository(temp_dir.path()));
    }

    #[test]
    fn test_is_repository_nonexistent() {
        assert!(!is_repository("/nonexistent/path/that/does/not/exist"));
    }

    #[tokio::test]
    async fn test_open_nonexistent_repo() {
        let result = open_repo("/nonexistent/path/that/does/not/exist").await;
        assert!(result.is_ok()); // AsyncTask succeeded
        let inner_result = result.unwrap();
        assert!(inner_result.is_err());

        match inner_result.unwrap_err() {
            GitError::InvalidInput(msg) => {
                assert!(msg.contains("does not exist"));
            }
            _ => panic!("Expected InvalidInput error"),
        }
    }

    #[tokio::test]
    async fn test_discover_nonexistent_path() {
        let result = discover_repo("/nonexistent/path/that/does/not/exist").await;
        assert!(result.is_ok()); // AsyncTask succeeded
        let inner_result = result.unwrap();
        assert!(inner_result.is_err());
    }

    #[tokio::test]
    async fn test_init_repo() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path().join("new-repo");

        let result = init_repo(&repo_path).await;
        assert!(result.is_ok());

        // Verify the repository was created
        assert!(is_repository(&repo_path));

        // Verify it's not bare
        let info = probe_repository(&repo_path).unwrap();
        assert!(!info.is_bare);
        assert!(info.work_dir.is_some());
    }

    #[tokio::test]
    async fn test_init_bare_repo() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path().join("bare-repo.git");

        let result = init_bare_repo(&repo_path).await;
        assert!(result.is_ok());

        // Verify the repository was created
        assert!(is_repository(&repo_path));

        // Verify it's bare
        let info = probe_repository(&repo_path).unwrap();
        assert!(info.is_bare);
        assert!(info.work_dir.is_none());
    }

    #[tokio::test]
    async fn test_init_existing_repo() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path().join("existing-repo");

        // Initialize once
        let result1 = init_repo(&repo_path).await;
        assert!(result1.is_ok());

        // Try to initialize again - should fail
        let result2 = init_repo(&repo_path).await;
        assert!(result2.is_ok()); // AsyncTask succeeded
        let inner_result = result2.unwrap();
        assert!(inner_result.is_err());

        match inner_result.unwrap_err() {
            GitError::InvalidInput(msg) => {
                assert!(msg.contains("already a Git repository"));
            }
            _ => panic!("Expected InvalidInput error"),
        }
    }

    #[tokio::test]
    async fn test_open_repo_integration() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path().join("test-repo");

        // First initialize a repository
        let _init_result = init_repo(&repo_path).await.unwrap();

        // Then open it
        let open_result = open_repo(&repo_path).await;
        assert!(open_result.is_ok());

        let repo_handle = open_result.unwrap().unwrap();
        assert!(!repo_handle.raw().unwrap().is_bare());
    }

    #[tokio::test]
    async fn test_discover_repo_integration() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path().join("test-repo");
        let subdir_path = repo_path.join("src").join("deep").join("nested");

        // Initialize a repository
        let _init_result = init_repo(&repo_path).await.unwrap();

        // Create nested subdirectories
        std::fs::create_dir_all(&subdir_path).unwrap();

        // Discover from nested directory
        let discover_result = discover_repo(&subdir_path).await;
        assert!(discover_result.is_ok());

        let repo_handle = discover_result.unwrap().unwrap();
        assert!(!repo_handle.raw().unwrap().is_bare());
    }

    #[test]
    fn test_repository_info() {
        let info = RepositoryInfo {
            path: PathBuf::from("/test/repo"),
            is_bare: false,
            git_dir: PathBuf::from("/test/repo/.git"),
            work_dir: Some(PathBuf::from("/test/repo")),
        };

        assert_eq!(info.path, PathBuf::from("/test/repo"));
        assert!(!info.is_bare);
        assert_eq!(info.git_dir, PathBuf::from("/test/repo/.git"));
        assert_eq!(info.work_dir, Some(PathBuf::from("/test/repo")));
    }

    #[test]
    fn test_repository_info_bare() {
        let info = RepositoryInfo {
            path: PathBuf::from("/test/bare.git"),
            is_bare: true,
            git_dir: PathBuf::from("/test/bare.git"),
            work_dir: None,
        };

        assert_eq!(info.path, PathBuf::from("/test/bare.git"));
        assert!(info.is_bare);
        assert_eq!(info.git_dir, PathBuf::from("/test/bare.git"));
        assert!(info.work_dir.is_none());
    }
}
