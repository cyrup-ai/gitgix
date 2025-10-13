# Task 04: Worktree Lock/Unlock - Prevent Accidental Deletion

## Objective
Implement worktree locking functionality to prevent deletion or modification of worktrees, especially useful for worktrees on external drives.

## Function Signatures

### Lock
```rust
pub fn worktree_lock(repo: RepoHandle, opts: WorktreeLockOpts) -> AsyncTask<GitResult<()>>
```

### Unlock
```rust
pub fn worktree_unlock(repo: RepoHandle, path: PathBuf) -> AsyncTask<GitResult<()>>
```

## Implementation Algorithm

### worktree_lock
```rust
async fn worktree_lock_impl(repo: RepoHandle, opts: WorktreeLockOpts) -> GitResult<()> {
    // 1. Find worktree by path
    let worktrees = repo.raw().worktrees()?;
    let proxy = find_worktree_by_path(&worktrees, &opts.path)
        .ok_or_else(|| GitError::WorktreeNotFound(opts.path.display().to_string()))?;

    // 2. Check if already locked
    if proxy.is_locked() {
        return Err(GitError::WorktreeLocked(
            proxy.id().to_string()
        ));
    }

    // 3. Write lock file
    let lock_file = proxy.git_dir().join("locked");
    let content = opts.reason.unwrap_or_default();

    std::fs::write(&lock_file, content)
        .map_err(|e| GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to create lock file at {}: {}", lock_file.display(), e)
        )))?;

    Ok(())
}
```

### worktree_unlock
```rust
async fn worktree_unlock_impl(repo: RepoHandle, path: PathBuf) -> GitResult<()> {
    // 1. Find worktree by path
    let worktrees = repo.raw().worktrees()?;
    let proxy = find_worktree_by_path(&worktrees, &path)
        .ok_or_else(|| GitError::WorktreeNotFound(path.display().to_string()))?;

    // 2. Check if locked
    if !proxy.is_locked() {
        return Err(GitError::InvalidInput(
            format!("Worktree '{}' is not locked", proxy.id())
        ));
    }

    // 3. Remove lock file
    let lock_file = proxy.git_dir().join("locked");

    std::fs::remove_file(&lock_file)
        .map_err(|e| GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to remove lock file at {}: {}", lock_file.display(), e)
        )))?;

    Ok(())
}
```

## Helper Functions

### Find Worktree by Path
```rust
fn find_worktree_by_path<'a>(
    worktrees: &'a [gix::worktree::Proxy<'_>],
    path: &Path,
) -> Option<&'a gix::worktree::Proxy<'a>> {
    // Canonicalize search path
    let canonical_path = path.canonicalize().ok()?;

    // Search by base path
    worktrees.iter().find(|proxy| {
        if let Ok(base) = proxy.base() {
            if let Ok(base_canonical) = base.canonicalize() {
                return base_canonical == canonical_path;
            }
        }
        false
    })
}
```

### Find Worktree by Name
```rust
fn find_worktree_by_name<'a>(
    worktrees: &'a [gix::worktree::Proxy<'_>],
    name: &str,
) -> Option<&'a gix::worktree::Proxy<'a>> {
    worktrees.iter().find(|proxy| {
        proxy.id().to_str() == Ok(name)
    })
}
```

## gix APIs Used

### Worktree Listing:
- `repo.worktrees()` - Get all linked worktrees
  - **Source**: `./tmp/gix/gix/src/repository/worktree.rs` (lines 13-32)

### Proxy Methods:
- `Proxy::git_dir()` - Get git directory path
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 52-54)

- `Proxy::base()` - Get worktree checkout path
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 39-49)

- `Proxy::is_locked()` - Check if locked
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 63-65)

- `Proxy::id()` - Get worktree name
  - **Source**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 57-60)

### Lock File Format:
The lock file at `.git/worktrees/<name>/locked` contains optional reason text.
- **Reference**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 71-75)

## Lock File Format

### Location
```
.git/worktrees/<worktree-name>/locked
```

### Content
```
[optional reason text]
```

### Examples
```bash
# Locked without reason
echo "" > .git/worktrees/feature/.locked

# Locked with reason
echo "Worktree on external drive" > .git/worktrees/feature/locked
```

## Reference Documentation

### Patterns:
- **Lock checking**: `./tmp/gix/gix/src/worktree/proxy.rs` (lines 63-75) - Lock detection
- **File writing**: `./tmp/gix/gix/src/create.rs` (lines 86-100) - write_file function
- **Error handling**: `./tmp/gitgix/src/git/branch.rs` (lines 328-334) - Validation errors

### Test References:
- **Lock testing**: `./tmp/gix/gix/tests/gix/repository/worktree.rs` (lines 294-344)

## Error Handling

### Lock Errors:
1. **Worktree not found**: WorktreeNotFound with path
2. **Already locked**: WorktreeLocked with worktree name
3. **I/O error**: Io error with context
4. **Main worktree**: Can't lock main worktree

### Unlock Errors:
1. **Worktree not found**: WorktreeNotFound with path
2. **Not locked**: InvalidInput indicating not locked
3. **I/O error**: Io error with context

## Testing

### Lock Tests:
```rust
#[tokio::test]
async fn test_lock_worktree() {
    let (repo, worktree_path) = setup_with_worktree().await;

    // Lock the worktree
    let opts = WorktreeLockOpts::new(worktree_path.clone())
        .reason("Testing lock");

    worktree_lock(repo.clone(), opts).await.unwrap();

    // Verify it's locked
    let worktrees = list_worktrees(repo.clone()).await.unwrap();
    let wt = worktrees.iter().find(|w| w.path == worktree_path).unwrap();
    assert!(wt.is_locked);
    assert_eq!(wt.lock_reason, Some("Testing lock".to_string()));
}

#[tokio::test]
async fn test_unlock_worktree() {
    let (repo, worktree_path) = setup_locked_worktree().await;

    // Unlock the worktree
    worktree_unlock(repo.clone(), worktree_path.clone()).await.unwrap();

    // Verify it's unlocked
    let worktrees = list_worktrees(repo).await.unwrap();
    let wt = worktrees.iter().find(|w| w.path == worktree_path).unwrap();
    assert!(!wt.is_locked);
}

#[tokio::test]
async fn test_double_lock() {
    let (repo, worktree_path) = setup_with_worktree().await;

    // First lock succeeds
    let opts = WorktreeLockOpts::new(worktree_path.clone());
    worktree_lock(repo.clone(), opts.clone()).await.unwrap();

    // Second lock fails
    let result = worktree_lock(repo, opts).await;
    assert!(matches!(result, Err(GitError::WorktreeLocked(_))));
}
```

### Edge Cases:
1. **Lock main worktree**: Should this be allowed?
2. **Lock non-existent**: Should error
3. **Unlock unlocked**: Should error or be idempotent?
4. **Lock file permissions**: Handle permission errors

## Acceptance Criteria

- [ ] Lock creates `.git/worktrees/<name>/locked` file
- [ ] Lock file contains optional reason text
- [ ] Unlock removes lock file successfully
- [ ] Cannot lock already locked worktree
- [ ] Cannot unlock unlocked worktree
- [ ] Worktree lookup by path works correctly
- [ ] Error messages are informative
- [ ] Integration with list_worktrees (shows lock status)
- [ ] Tests cover all edge cases

## Estimated Effort
3-4 hours

## Dependencies
- Task 01: Worktree Infrastructure
- Task 02: List Worktrees (for testing)

## Next Task
Task 05: Implement worktree_remove
