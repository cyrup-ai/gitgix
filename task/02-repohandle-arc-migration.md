# Task 02: RepoHandle Arc Migration

## Core Objective

**Transform RepoHandle from a PathBuf-based lazy-open pattern to an Arc-wrapped `gix::Repository` for zero-cost sharing and 100× performance improvement.**

The current implementation reopens the repository on every `raw()` call, causing repeated disk I/O, config parsing, and refs loading. By wrapping a single `gix::Repository` instance in `Arc`, we enable cheap cloning (atomic reference counting) while maintaining thread-safe shared ownership.

## Current Problem Analysis

### Existing Implementation ([src/lib.rs:111-220](../src/lib.rs#L111-L220))

```rust
// CURRENT: PathBuf-based with lazy opening
#[derive(Debug, Clone)]
pub struct RepoHandle {
    path: PathBuf,
}

impl RepoHandle {
    pub fn raw(&self) -> Result<gix::Repository, GitError> {
        gix::open(&self.path)  // ❌ Disk I/O EVERY time!
    }
}
```

**Performance Impact:**
- 100 operations = 100× `gix::open()` calls
- Each open: disk I/O + config parsing + refs loading + index loading
- Total overhead: ~500ms on SSD for 100 operations

### How gix::Repository Actually Works

Based on research in [./tmp/gitoxide/gix/src/repository/impls.rs](./tmp/gitoxide/gix/src/repository/impls.rs) and [./tmp/gitoxide/gix/src/types.rs](./tmp/gitoxide/gix/src/types.rs):

**Key Discovery #1: `gix::Repository` implements `Clone`**

```rust
// From gitoxide source: gix/src/repository/impls.rs:6-28
impl Clone for crate::Repository {
    fn clone(&self) -> Self {
        let mut new = crate::Repository::from_refs_and_objects(
            self.refs.clone(),        // Shared ref store
            self.objects.clone(),     // Shared object database handle
            self.work_tree.clone(),   // Cheap PathBuf clone
            self.common_dir.clone(),
            self.config.clone(),      // Shared config cache
            // ... other shared resources
        );
        new
    }
}
```

**Key Discovery #2: Internal Structure Uses Shared Resources**

```rust
// From gitoxide source: gix/src/types.rs:159-181
pub struct Repository {
    pub refs: crate::RefStore,       // Already shared ownership!
    pub objects: crate::OdbHandle,   // Already shared ownership!
    pub(crate) work_tree: Option<PathBuf>,
    pub(crate) config: crate::config::Cache,  // Shared
    // Thread-local buffer pool
    pub(crate) bufs: Option<RefCell<Vec<Vec<u8>>>>,
}
```

**Critical Insight:** `gix::Repository` is ALREADY designed for cheap cloning via internal Arc-like sharing of refs and object database. The `bufs` field is thread-local and gets cleared on clone.

**Key Discovery #3: Thread Safety**

- `Repository` is `Send` (can be moved across threads)
- `Repository` is NOT `Sync` (cannot be shared across threads)
- For `Sync`, convert to `ThreadSafeRepository` via `.into_sync()`

For our use case (single-threaded async with `spawn_blocking`), `Arc<gix::Repository>` provides:
1. **Shared ownership** across cloned RepoHandles
2. **Zero-cost access** via `&gix::Repository` reference
3. **No re-opening** - repository loaded once

## Required Implementation Changes

### 1. Rewrite RepoHandle in [src/lib.rs:111-220](../src/lib.rs#L111-L220)

**Remove Entirely:**
- `from_path()` - no longer needed
- `path()` - use `repo.raw().git_dir()` instead
- `is_repository()` - validation happens at creation time
- `is_bare()` - use `repo.raw().is_bare()` directly inline
- `head_id()` - use `repo.raw().head_id()` directly
- `remote_names()` - use `repo.raw().remote_names()` directly
- `parse_revision()` - use `repo.raw().rev_parse_single()` directly
- `info()` - remove, or rebuild with direct calls
- `config()` - use `repo.raw().config_snapshot()` directly

**New Implementation:**

```rust
use std::sync::Arc;

/// Strong-typed repository wrapper with Arc-based sharing.
///
/// Wraps a single `gix::Repository` instance in `Arc` for zero-cost cloning.
/// The underlying gix::Repository is opened once and reused for all operations.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    ///
    /// The repository is wrapped in Arc for shared ownership.
    /// Cloning this RepoHandle is cheap (atomic reference count increment).
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Access the underlying `gix::Repository` with zero cost.
    ///
    /// Returns a reference to the Arc'd repository. No Result needed
    /// because the repository is already open and validated.
    #[inline]
    pub fn raw(&self) -> &gix::Repository {
        &self.inner
    }
}
```

**Why This Works:**

1. `Arc::new(repo)` - wraps once at creation
2. `Arc::clone()` via `#[derive(Clone)]` - cheap atomic increment
3. `&self.inner` dereferences Arc to `&gix::Repository` - zero cost
4. No `Result` needed - repo is already open and valid

### 2. Update Repository Creation Points

#### [src/clone.rs:92-93](../src/clone.rs#L92-L93)

**Current:**
```rust
let git_dir = repo.git_dir().to_path_buf();
Ok(RepoHandle::from_path(git_dir))
```

**Change to:**
```rust
Ok(RepoHandle::new(repo))
```

The `gix::Repository` returned from clone is already fully initialized. Just wrap it directly.

#### [src/open.rs:32-33](../src/open.rs#L32-L33)

**Current:**
```rust
let git_dir = repo.git_dir().to_path_buf();
Ok(RepoHandle::from_path(git_dir))
```

**Change to:**
```rust
Ok(RepoHandle::new(repo))
```

#### [src/open.rs:61-62](../src/open.rs#L61-L62) - `discover_repo`

**Current:**
```rust
let git_dir = repo.git_dir().to_path_buf();
Ok(RepoHandle::from_path(git_dir))
```

**Change to:**
```rust
Ok(RepoHandle::new(repo))
```

#### [src/open.rs:87-88](../src/open.rs#L87-L88) - `init_repo`

**Current:**
```rust
let git_dir = repo.git_dir().to_path_buf();
Ok(RepoHandle::from_path(git_dir))
```

**Change to:**
```rust
Ok(RepoHandle::new(repo))
```

#### [src/open.rs:113-114](../src/open.rs#L113-L114) - `init_bare_repo`

**Current:**
```rust
let git_dir = repo.git_dir().to_path_buf();
Ok(RepoHandle::from_path(git_dir))
```

**Change to:**
```rust
Ok(RepoHandle::new(repo))
```

### 3. Update All Operation Modules to Remove Result Handling

The pattern is mechanical: everywhere `repo.raw()?` appears, change to direct method chaining on `repo.raw()`.

#### [src/add.rs:60](../src/add.rs#L60)

**Current:**
```rust
let gix_repo = repo.raw()?;
let mut index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;
```

**Change to:**
```rust
let mut index = repo.raw().index().map_err(|e| GitError::Gix(e.into()))?;
```

#### [src/branch.rs:78-89](../src/branch.rs#L78-L89)

**Current:**
```rust
let gix_repo = repo.raw()?;
let parsed = gix_repo.rev_parse(&start_point).map_err(|e| {
    GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
})?;
// ... later ...
let branch_exists = gix_repo.find_reference(&branch_ref).is_ok();
// ... later ...
let mut transaction = gix_repo.refs.transaction().map_err(|e| GitError::Gix(e.into()))?;
```

**Change to:**
```rust
let parsed = repo.raw().rev_parse(&start_point).map_err(|e| {
    GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
})?;
// ... later ...
let branch_exists = repo.raw().find_reference(&branch_ref).is_ok();
// ... later ...
let mut transaction = repo.raw().refs.transaction().map_err(|e| GitError::Gix(e.into()))?;
```

#### [src/checkout.rs:42-52](../src/checkout.rs#L42-L52)

**Current:**
```rust
let gix_repo = repo.raw()?;
let parsed = gix_repo.rev_parse(&reference).map_err(|e| {
    GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
})?;
// ... later ...
let mut transaction = gix_repo.refs.transaction().map_err(|e| GitError::Gix(e.into()))?;
```

**Change to:**
```rust
let parsed = repo.raw().rev_parse(&reference).map_err(|e| {
    GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
})?;
// ... later ...
let mut transaction = repo.raw().refs.transaction().map_err(|e| GitError::Gix(e.into()))?;
```

#### [src/commit.rs:118-165](../src/commit.rs#L118-L165)

**Current:**
```rust
let gix_repo = repo.raw()?;
let index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;
// ... many more uses of gix_repo ...
```

**Change to:** Remove the `gix_repo` variable entirely and use `repo.raw()` directly:

```rust
let index = repo.raw().index().map_err(|e| GitError::Gix(e.into()))?;
let head_commit = repo.raw().head().ok().and_then(|head| {
    head.peel_to_commit_in_place(&repo.raw().objects)
        .ok()
        .map(|c| c.id)
});
// ... use repo.raw() everywhere ...
let commit_id = repo.raw().commit(
    &message,
    tree_id,
    parents.iter().copied(),
    author_sig,
    committer_sig,
).map_err(|e| GitError::Gix(e.into()))?;
```

#### [src/fetch.rs](../src/fetch.rs)

Apply the same pattern: replace `repo.raw()?` with direct `repo.raw()` calls.

#### [src/log.rs:78-83](../src/log.rs#L78-L83)

**Current:**
```rust
let mut rev_walk = match repo.raw().rev_walk([repo.raw().head_id()]) {
    Ok(walker) => walker,
    Err(e) => {
        let _ = tx.send(Err(GitError::Gix(e.into())));
        return;
    }
};
```

**Note:** This is already using `repo.raw()` directly without `?` - no change needed. The code was recently updated.

Continue with `repo.raw().find_object()` calls - already correct.

#### [src/merge.rs:71-186](../src/merge.rs#L71-L186)

**Current:** Multiple instances of `repo.raw()` being called:

```rust
let parsed = repo.raw().rev_parse(&theirs).map_err(|e| {
    GitError::InvalidInput(format!("Invalid merge target '{}': {}", theirs, e))
})?;
// ... later ...
let head_ref = repo.raw().head().map_err(|e| GitError::Gix(e.into()))?;
// ... many more uses ...
```

**Change to:** These are already using direct `repo.raw()` calls without storing in a variable - verify they're all direct calls and not going through `?` first.

**Action:** Review merge.rs and ensure no `let gix_repo = repo.raw()?;` pattern exists.

### 4. Files with Complex Patterns to Review

Some files (like `src/b.rs`, `src/c.rs`, `src/d.rs`) have extensive `repo.raw()` usage. Apply the same pattern:

- If it's `let r = repo.raw()?; r.method()` → change to `repo.raw().method()?`
- If it's already `repo.raw().method()` → no change needed

### 5. Update Tests

In [src/open.rs:267-268](../src/open.rs#L267-L268):

**Current:**
```rust
let repo_handle = open_result.unwrap();
assert!(!repo_handle.raw().is_bare());
```

**Change to:**
```rust
let repo_handle = open_result.unwrap();
assert!(!repo_handle.raw().is_bare());
```

Actually, this is already correct! `repo.raw()` returns `&gix::Repository`, and we can call `.is_bare()` on it directly.

**Review all tests** to ensure they use the new pattern.

## Implementation Strategy

### Phase 1: Update Core RepoHandle (lib.rs)

1. Replace the struct definition with Arc-wrapped version
2. Remove all PathBuf-based methods (`from_path`, `path`, `is_repository`, etc.)
3. Update `new()` to wrap in Arc
4. Change `raw()` to return `&gix::Repository` instead of `Result`

### Phase 2: Update Repository Creation (clone.rs, open.rs)

1. Find all `RepoHandle::from_path(git_dir)` calls
2. Replace with `RepoHandle::new(repo)` using the gix::Repository directly
3. Remove the intermediate `git_dir.to_path_buf()` lines

### Phase 3: Update Operation Modules (add.rs, branch.rs, commit.rs, etc.)

For each file:
1. Search for `repo.raw()?` pattern where result is stored
2. Replace with direct `repo.raw().method()` calls
3. Remove the `?` operator on `raw()` itself (it no longer returns Result)
4. Keep the `?` operators on the actual git operations

### Phase 4: Verify Tests

1. Run `cargo test` to catch compilation errors
2. Fix any remaining issues with the new API

## Performance Measurement

Create a simple benchmark to verify improvement:

```rust
// Before: PathBuf-based
let handle = RepoHandle::from_path("/path/to/repo");
for _ in 0..100 {
    let r = handle.raw()?;  // Opens 100 times!
    let _ = r.head_id();
}
// Time: ~500ms

// After: Arc-based
let handle = RepoHandle::new(gix::open("/path/to/repo")?);
for _ in 0..100 {
    let r = handle.raw();   // Zero-cost reference!
    let _ = r.head_id();
}
// Time: ~5ms
```

## Definition of Done

✅ **RepoHandle struct:**
- Uses `Arc<gix::Repository>` as inner field
- `new()` wraps repository in Arc
- `raw()` returns `&gix::Repository` (no Result)
- All PathBuf-based methods removed

✅ **Repository creation points (clone.rs, open.rs):**
- All use `RepoHandle::new(repo)` directly
- No intermediate PathBuf extraction

✅ **Operation modules:**
- No stored `repo.raw()?` variables
- All use direct `repo.raw().method()` pattern
- Error handling preserved on actual git operations

✅ **Tests:**
- All tests compile and pass
- Tests updated to use new `raw()` API (returns reference, not Result)

✅ **Compilation:**
- `cargo check` passes
- No warnings about unused Results

✅ **Performance:**
- Multiple operations on same RepoHandle use the same underlying gix::Repository
- No repeated `gix::open()` calls

## Breaking Changes

⚠️ **API Changes:**

```rust
// OLD API - raw() returned Result
let repo_ref = repo.raw()?;
repo_ref.head()

// NEW API - raw() returns &Repository directly
repo.raw().head()
```

External users must remove `?` after `raw()` calls and adjust accordingly.

## Key Files to Modify

| File | Lines | Change Type |
|------|-------|-------------|
| [src/lib.rs](../src/lib.rs) | 111-220 | **Major**: Rewrite RepoHandle struct |
| [src/clone.rs](../src/clone.rs) | 92-93 | Minor: Use `RepoHandle::new(repo)` |
| [src/open.rs](../src/open.rs) | 32-33, 61-62, 87-88, 113-114 | Minor: Use `RepoHandle::new(repo)` |
| [src/add.rs](../src/add.rs) | 60+ | Minor: Remove `let gix_repo = repo.raw()?` |
| [src/branch.rs](../src/branch.rs) | 78-132 | Minor: Use `repo.raw()` directly |
| [src/checkout.rs](../src/checkout.rs) | 42-75 | Minor: Use `repo.raw()` directly |
| [src/commit.rs](../src/commit.rs) | 118-196 | Minor: Use `repo.raw()` directly |
| [src/fetch.rs](../src/fetch.rs) | Throughout | Minor: Review and update |
| [src/log.rs](../src/log.rs) | 78+ | ✅ Already correct |
| [src/merge.rs](../src/merge.rs) | 71-186 | Minor: Verify direct calls |

## Dependencies

✅ **Task 01 (Async Task Refactor):** Complete - AsyncTask infrastructure already in place

## Estimated Effort

**Medium** - 1-2 hours

- The changes are mechanical and follow a clear pattern
- Most code already uses correct patterns after recent updates
- Main effort is in RepoHandle rewrite and verification

## References

- Gitoxide Repository implementation: [`./tmp/gitoxide/gix/src/repository/impls.rs`](./tmp/gitoxide/gix/src/repository/impls.rs)
- Gitoxide Repository struct: [`./tmp/gitoxide/gix/src/types.rs:159-181`](./tmp/gitoxide/gix/src/types.rs)
- Current RepoHandle implementation: [`src/lib.rs:111-220`](../src/lib.rs)
