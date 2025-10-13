# Task 05: Worktree Remove & Prune - Cleanup Operations

## Objective
Implement worktree removal and pruning functionality to clean up worktrees and stale metadata.

## Function Signatures

### Remove
```rust
pub fn worktree_remove(repo: RepoHandle, opts: WorktreeRemoveOpts) -> AsyncTask<GitResult<()>>
```

### Prune
```rust
pub fn worktree_prune(repo: RepoHandle) -> AsyncTask<GitResult<Vec<String>>>
```

## Implementation Algorithm

### worktree_remove

```rust
async fn worktree_remove_impl(repo: RepoHandle, opts: WorktreeRemoveOpts) -> GitResult<()> {
    // 1. Find worktree by path
    let worktrees = repo.raw().worktrees()?;
    let proxy = find_worktree_by_path(&worktrees, &opts.path)
        .ok_or_else(|| GitError::WorktreeNotFound(opts.path.display().to_string()))?;

    // 2. Validate not main worktree
    // Main worktree cannot be removed
    if !proxy.git_dir().parent()
        .and_then(|p| p.file_name())
        .map(|n| n == "worktrees")
        .unwrap_or(false)
    {
        return Err(GitError::CannotModifyMainWorktree);
    }

    // 3. Check if locked
    if proxy.is_locked() && !opts.force {
        return Err(GitError::WorktreeLocked(
            proxy.id().to_string()
        ));
    }

    // 4. Get paths before consuming proxy
    let git_dir = proxy.git_dir().to_path_buf();
    let worktree_path = proxy.base()?;

    // 5. Remove worktree directory (optional - files might be valuable)
    // Only remove if worktree_path exists and force is set
    if worktree_path.exists() {
        std::fs::remove_dir_all(&worktree_path)
            .map_err(|e| GitError::Io(std::io::Error::new(
                e.kind(),
                format!("Failed to remove worktree directory at {}: {}",
                        worktree_path.display(), e)
            )))?;
    }

    // 6. Remove worktree admin directory
    std::fs::remove_dir_all(&git_dir)
        .map_err(|e| GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to remove worktree git directory at {}: {}",
                    git_dir.display(), e)
        )))?;

    Ok(())
}
```

### worktree_prune

```rust
async fn worktree_prune_impl(repo: RepoHandle) -> GitResult<Vec<String>> {
    let mut pruned = Vec::new();

    // 1. Get all linked worktrees
    let worktrees = repo.raw().worktrees()?;

    // 2. Check each worktree for validity
    for proxy in worktrees {
        let should_prune = match proxy.base() {
            Ok(base) => {
                // Prune if:
                // - Worktree directory doesn't exist
                // - .git file is missing or invalid
                !base.exists() || !base.join(".git").exists()
            }
            Err(_) => {
                // Prune if gitdir file is invalid/missing
                true
            }
        };

        if should_prune {
            let git_dir = proxy.git_dir().to_path_buf();
            let name = proxy.id().to_string();

            // Remove stale worktree admin directory
            if let Err(e) = std::fs::remove_dir_all(&git_dir) {
                eprintln!("Warning: Failed to prune {}: {}", name, e);
                continue;
            }

            pruned.push(name);
        }
    }

    Ok(pruned)
}
```

## Helper Functions

### Validate Not Main Worktree
```rust
fn is_main_worktree(proxy: &gix::worktree::Proxy) -> bool {
    // Main worktree git_dir is directly in .git, not .git/worktrees/<name>
    !proxy.git_dir()
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n == "worktrees")
        .unwrap_or(false)
}
```

### Safe Directory Removal
```rust
fn remove_directory_safely(path: &Path) -> GitResult<()> {
    if !path.exists() {
        return Ok(());
    }

    std::fs::remove_dir_all(path)
        .map_err(|e| GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to remove directory at {}: {}", path.display(), e)
        )))
}
```

## gix APIs Used

### Worktree Operations:
- `repo.worktrees()` - List all linked worktrees
  - **Source**: `./tmp/gix/gix/src/repository/worktree.rs` (lines 13-32)

### Proxy Methods:
- `Proxy::git_dir()` - Get git directory path
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 52-54)

- `Proxy::base()` - Get worktree path
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 39-49)

- `Proxy::is_locked()` - Check lock status
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 63-65)

- `Proxy::id()` - Get worktree name
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 57-60)

## Git Worktree Structure

### Directories to Remove:

#### For worktree_remove:
```
1. Worktree directory (optional):
   /path/to/worktree/
   ├── .git           (gitdir file)
   └── [files...]

2. Admin directory (required):
   .git/worktrees/<name>/
   ├── gitdir
   ├── HEAD
   ├── commondir
   └── locked (if exists)
```

#### For worktree_prune:
Only remove `.git/worktrees/<name>/` if worktree is invalid/missing.

## Reference Documentation

### Patterns:
- **Directory removal**: Standard library `std::fs::remove_dir_all`
- **Error handling**: `./tmp/gitgix/src/git/branch.rs` (lines 482-509) - delete_branch validation
- **Path validation**: `./tmp/gix/gix/src/create.rs` (lines 103-108) - Directory handling

### Test References:
- **Worktree iteration**: `./tmp/gix/gix/tests/gix/repository/worktree.rs` (lines 294-344)
- **Stale worktrees**: Look for "prunable" in tests

## Error Handling

### Remove Errors:
1. **Worktree not found**: WorktreeNotFound
2. **Main worktree**: CannotModifyMainWorktree
3. **Locked worktree**: WorktreeLocked (unless force)
4. **I/O errors**: Io with detailed context
5. **Permission denied**: Io with permission error

### Prune Errors:
- Best effort: Continue on individual failures
- Return list of successfully pruned worktrees
- Warn on failures (don't error out)

## Safety Considerations

### Remove Safety:
1. **Never remove main worktree**: Validate before removal
2. **Locked worktrees**: Require force flag
3. **Data loss warning**: Worktree files are deleted
4. **Atomic operation**: Try to make removal atomic

### Prune Safety:
1. **Only remove invalid**: Don't touch valid worktrees
2. **Check carefully**: Verify worktree is actually invalid
3. **Best effort**: Don't fail entire operation on one error
4. **Logging**: Warn about failures

## Testing

### Remove Tests:
```rust
#[tokio::test]
async fn test_remove_worktree() {
    let (repo, worktree_path) = setup_with_worktree().await;

    // Remove the worktree
    let opts = WorktreeRemoveOpts::new(worktree_path.clone());
    worktree_remove(repo.clone(), opts).await.unwrap();

    // Verify it's gone
    assert!(!worktree_path.exists());
    let worktrees = list_worktrees(repo).await.unwrap();
    assert_eq!(worktrees.len(), 1); // Only main worktree
}

#[tokio::test]
async fn test_remove_locked_worktree() {
    let (repo, worktree_path) = setup_locked_worktree().await;

    // Try to remove without force
    let opts = WorktreeRemoveOpts::new(worktree_path.clone());
    let result = worktree_remove(repo.clone(), opts).await;
    assert!(matches!(result, Err(GitError::WorktreeLocked(_))));

    // Remove with force
    let opts = WorktreeRemoveOpts::new(worktree_path.clone()).force(true);
    worktree_remove(repo, opts).await.unwrap();
}

#[tokio::test]
async fn test_cannot_remove_main_worktree() {
    let repo = setup_repo().await;
    let main_path = repo.raw().workdir().unwrap().to_path_buf();

    let opts = WorktreeRemoveOpts::new(main_path);
    let result = worktree_remove(repo, opts).await;
    assert!(matches!(result, Err(GitError::CannotModifyMainWorktree)));
}
```

### Prune Tests:
```rust
#[tokio::test]
async fn test_prune_stale_worktrees() {
    let (repo, worktree_path) = setup_with_worktree().await;

    // Delete worktree directory but leave admin directory
    std::fs::remove_dir_all(&worktree_path).unwrap();

    // Prune should remove the stale entry
    let pruned = worktree_prune(repo.clone()).await.unwrap();
    assert_eq!(pruned.len(), 1);

    // Verify it's gone from list
    let worktrees = list_worktrees(repo).await.unwrap();
    assert_eq!(worktrees.len(), 1); // Only main
}

#[tokio::test]
async fn test_prune_no_stale_worktrees() {
    let (repo, _) = setup_with_worktree().await;

    // All worktrees valid
    let pruned = worktree_prune(repo).await.unwrap();
    assert_eq!(pruned.len(), 0);
}
```

### Edge Cases:
1. **Remove non-existent**: Should error
2. **Remove main worktree**: Should error
3. **Prune with no stale**: Should return empty list
4. **Prune with permission errors**: Should continue
5. **Remove already removed**: Should handle gracefully

## Acceptance Criteria

### worktree_remove:
- [ ] Removes worktree directory
- [ ] Removes admin directory (`.git/worktrees/<name>/`)
- [ ] Cannot remove main worktree
- [ ] Respects lock status (unless force)
- [ ] Comprehensive error handling
- [ ] Safe removal with cleanup

### worktree_prune:
- [ ] Identifies stale worktrees correctly
- [ ] Removes admin directories for stale worktrees
- [ ] Returns list of pruned worktrees
- [ ] Continues on individual failures
- [ ] Doesn't touch valid worktrees
- [ ] Best-effort operation

## Estimated Effort
4-5 hours

## Dependencies
- Task 01: Worktree Infrastructure
- Task 02: List Worktrees
- Task 04: Lock/Unlock (for testing locked removal)

## Next Task
Integration testing and documentation
