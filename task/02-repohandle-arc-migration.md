# Task 02: RepoHandle Arc Migration

## Objective
Replace PathBuf-based RepoHandle with Arc-wrapped repository for zero-allocation sharing and blazing-fast performance.

## Current Problem
```rust
// SLOW - reopens repo on EVERY call
pub struct RepoHandle {
    path: PathBuf,
}
pub fn raw(&self) -> Result<gix::Repository, GitError> {
    gix::open(&self.path)  // Disk I/O every time!
}
```

**Performance Impact:** 100 operations = 100× disk I/O, config parsing, refs loading.

## Required Changes

### 1. Rewrite RepoHandle in lib.rs

**Location:** `src/lib.rs` lines 111-220

**New Implementation:**
```rust
use std::sync::Arc;

/// Strong-typed repository wrapper with zero-copy sharing.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Access the underlying `gix::Repository` with zero cost.
    #[inline]
    pub fn raw(&self) -> &gix::Repository {
        &self.inner
    }

    /// Resolve a reference spec (branch, tag, commit) to an object.
    pub(crate) fn resolve(&self, spec: &str) -> GitResult<gix::Object<'_>> {
        self.inner
            .rev_parse_single(spec)
            .map_err(|e| GitError::InvalidInput(format!("invalid ref `{spec}`: {e}")))
            .and_then(|parsed| {
                self.inner.find_object(parsed.id).map_err(GitError::from)
            })
    }

    /// Get current branch head for reference transactions.
    pub(crate) fn branch_head(
        &self,
        name: &str,
    ) -> GitResult<Option<gix::refs::transaction::PreviousValue>> {
        match self.inner.find_reference(&format!("refs/heads/{name}")) {
            Ok(r) => Ok(Some(gix::refs::transaction::PreviousValue::MustExistAndMatch {
                target: r.target().to_owned(),
                log: r.log_id().ok().map(Into::into),
            })),
            Err(gix::refs::find::existing::Error::NotFound) => Ok(None),
            Err(e) => Err(GitError::from(e.into())),
        }
    }
}
```

### 2. Update All Operation Modules

**Files to update:**
- `src/clone.rs` - Change return to use Arc-wrapped handle
- `src/open.rs` - Change return to use Arc-wrapped handle  
- `src/add.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/branch.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/checkout.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/commit.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/fetch.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/merge.rs` - Remove `repo.raw()?`, use `repo.raw()` directly
- `src/log.rs` - Remove `repo.raw()?`, use `repo.raw()` directly

**Pattern to apply everywhere:**
```rust
// OLD (with Result):
let repo = repo.raw()?;
let index = repo.index()?;

// NEW (direct reference):
let index = repo.raw().index()?;
```

### 3. Remove PathBuf-based Methods

**Delete from RepoHandle:**
- `from_path()` method
- `path()` method
- `is_repository()` method (checking after Arc makes no sense)
- `is_bare()` method (can inline where needed)
- All other helper methods that were PathBuf-specific

## Validation Criteria

✅ RepoHandle uses `Arc<gix::Repository>`  
✅ `raw()` returns `&gix::Repository` not `Result`  
✅ All operations use direct reference, no repeated opens  
✅ Zero `unwrap()` or `expect()` in implementation  
✅ Helper methods `resolve()` and `branch_head()` work correctly  
✅ Performance test shows 100× operations only open repo once  

## Breaking Changes

⚠️ **API Changes:**
```rust
// OLD API:
repo.raw()? // Returns Result

// NEW API:
repo.raw()  // Returns &gix::Repository directly
```

Users will need to adjust error handling from:
```rust
let r = repo.raw()?;
```

To:
```rust
// Just use repo.raw() directly in chains
```

## Performance Gains

**Before:** 100 operations  
- Disk I/O: 100× `open()` calls
- Config parsing: 100×
- Refs loading: 100×
- **Total: ~500ms on SSD**

**After:** 100 operations
- Disk I/O: 1× `open()` call
- Arc clone: 100× (atomic increment = 300 CPU cycles)
- **Total: ~5ms on SSD**

**🚀 100× faster for multi-operation workflows**

## Dependencies
- Task 01 must be complete (async primitives)

## Estimated Complexity
**Medium** - Touches all operation modules but changes are mechanical.
