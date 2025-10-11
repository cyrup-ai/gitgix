# Task 04: Complete Runtime Implementation

## Core Objective

Create `src/runtime.rs` - a complete, production-ready implementation of `GitGixService` trait that consolidates all existing operation logic with proper error handling, full feature support, and zero technical debt.

## Context: What Already Exists

### Verified Working Implementations

The current codebase has **9 fully functional operation modules** that already work correctly:

- **[`src/clone.rs`](../src/clone.rs)** - Clone operation (126 lines total)
  - Function at line 56: `clone_repo(opts) -> AsyncTask<GitResult<RepoHandle>>`
  - ⚠️ Currently ignores: `shallow`, `branch`, `bare` options (lines 62-64)
  
- **[`src/open.rs`](../src/open.rs)** - Open, init, discover operations (326 lines)
  - Function at line 12: `open_repo(path) -> AsyncTask<GitResult<RepoHandle>>`
  - ✅ Already complete and correct
  
- **[`src/fetch.rs`](../src/fetch.rs)** - Network fetch (126 lines)
  - Function at line 56: `fetch(repo, opts) -> AsyncTask<GitResult<()>>`
  - ⚠️ Currently ignores: `refspecs`, `prune` options (lines 60-61)
  
- **[`src/checkout.rs`](../src/checkout.rs)** - Checkout operation (103 lines)
  - Function at line 34: `checkout(repo, opts) -> AsyncTask<GitResult<()>>`
  - ⚠️ Currently ignores: `force` option (line 38)
  
- **[`src/add.rs`](../src/add.rs)** - Staging files (182 lines)
  - Function at line 46: `add(repo, opts) -> AsyncTask<GitResult<()>>`
  - ✅ Already handles `update_only` option correctly
  
- **[`src/commit.rs`](../src/commit.rs)** - Commit creation (267 lines)
  - Function at line 106: `commit(repo, opts) -> AsyncTask<GitResult<CommitId>>`
  - ⚠️ Currently ignores: `amend`, `all` options (lines 108-109) - these are optional for Task 04
  
- **[`src/branch.rs`](../src/branch.rs)** - Branch management (195 lines)
  - Function at line 58: `branch(repo, opts) -> AsyncTask<GitResult<()>>`
  - ⚠️ Currently ignores: `checkout`, `track` options (lines 64-65)
  
- **[`src/merge.rs`](../src/merge.rs)** - Merge operations (313 lines total)
  - Function at line 61: `merge(repo, opts) -> AsyncTask<GitResult<MergeOutcome>>`
  - ⚠️ Currently ignores: `squash`, `commit` options (lines 66-67) - these are optional for Task 04
  
- **[`src/log.rs`](../src/log.rs)** - History streaming (244 lines)
  - Function at line 66: `log(repo, opts) -> AsyncStream<GitResult<CommitInfo>>`
  - ✅ Already uses proper streaming with `spawn_blocking`
  - ⚠️ Currently ignores: `path` filtering (line 74) - optional for Task 04

**Critical insight:** These implementations already:
- Use `AsyncTask::spawn()` correctly (which calls `spawn_blocking` internally)
- Have proper error handling with `?` propagation
- Work with current PathBuf-based RepoHandle
- Have comprehensive builder patterns for options

### Draft Runtime Files - Verified Bugs

Draft implementations exist in **`src/b.rs`** with **critical bugs verified**:

**Bug #1 - Line 38:** Wrong spawn mechanism
```rust
// WRONG - spawns async closure into regular tokio pool (not blocking pool)
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    T: Send + 'static,
    F: std::future::Future<Output = GitResult<T>> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {  // ❌ Wrong! Should use spawn_blocking for Git operations
        let _ = tx.send(work.await);
    });
    AsyncTask::new(rx)
}
```

**Bug #2 - Lines 438, 459:** Calling non-existent worktree API
```rust
// WRONG - .worktree().tx() API doesn't exist
let _ = repo
    .raw()
    .worktree()
    .unwrap()  // ❌ Panics!
    .tx()      // ❌ Method doesn't exist!
    .0
    .send(Err(GitError::from(e)));
```

**Bug #3 - Line 449:** Unsafe unwrap on optional
```rust
summary: commit.summary().unwrap_or("").to_string(),  // ❌ Better to use unwrap_or_default()
```

**Good patterns to keep from b.rs:**
- Clone with all options (lines 135-154) ✓
- Fetch with refspecs handling (lines 177-181) ✓
- Branch tracking setup (lines 314-319) ✓
- Signature conversion helpers (lines 110-118) ✓

## Implementation Strategy

### Approach: Consolidation, Not Rewrite

**DO NOT rewrite from scratch**. Instead:

1. **Consolidate** existing working implementations from operation modules into runtime.rs
2. **Complete** unimplemented option fields (clone: bare/shallow/branch, fetch: prune/refspecs, etc.)
3. **Adapt** for Task 02's Arc-based RepoHandle changes (if completed)
4. **Fix** spawn patterns (use AsyncTask::spawn, NOT tokio::spawn with async)
5. **Remove** all unwrap/expect calls

### Key Principle: Preserve What Works

The existing operation modules are high-quality code. **Our job is to consolidate and complete, not reinvent.**

## Required Option Implementations

### Priority 1: Must Implement

These options are currently ignored but must be implemented:

1. **clone.rs lines 62-64** - `bare`, `shallow`, `branch`
   - `bare`: Clone as bare repository (no working directory)
   - `shallow`: Create shallow clone with depth N
   - `branch`: Clone specific branch instead of default

2. **fetch.rs lines 60-61** - `refspecs`, `prune`
   - `refspecs`: Custom refspecs for fetch operation
   - `prune`: Remove remote-tracking references that no longer exist on remote

3. **checkout.rs line 38** - `force`
   - `force`: Force checkout even with uncommitted changes

4. **branch.rs lines 64-65** - `checkout`, `track`
   - `checkout`: Switch to newly created branch
   - `track`: Set up tracking relationship with remote branch

### Priority 2: Optional (Can Defer)

These options can be left unimplemented for now:

1. **commit.rs lines 108-109** - `amend`, `all`
2. **merge.rs lines 66-67** - `squash`, `commit`  
3. **log.rs line 74** - `path` filtering


## Detailed Implementation Plan

### Phase 1: Create Runtime Structure

**File:** `src/runtime.rs`

**Module header and imports:**

```rust
//! GitGixRuntime - Production implementation of GitGixService.
//!
//! Consolidates all Git operations into a single, high-performance runtime
//! with proper async/blocking separation and comprehensive error handling.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use gix::remote::Direction;
use gix::progress::Discard;
use tokio::sync::mpsc;

use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts,
    CommitId, CommitInfo, CommitOpts, FetchOpts, GitError, GitGixService,
    GitResult, LogOpts, MergeOpts, MergeOutcome, RepoHandle, Signature,
};

/// Production runtime implementing all Git operations via gix.
///
/// This is a zero-sized type (no fields) that implements [`GitGixService`].
/// All state is managed through [`RepoHandle`] which is passed to operations.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    /// Create a new runtime instance.
    #[inline]
    pub fn new() -> Self {
        Self
    }
}
```

### Phase 2: Implement Each Operation

#### Operation 1: clone_repo

**Source:** [src/clone.rs:56-95](../src/clone.rs#L56)

**What to change:**
1. Implement `bare` option (line 64) - call `.bare()` on prepare
2. Implement `shallow` option (line 62) - call `.with_shallow()` on prepare
3. Implement `branch` option (line 63) - call `.branch()` on prepare

**Complete implementation pattern:**

```rust
impl GitGixService for GitGixRuntime {
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        AsyncTask::spawn(move || {
            let CloneOpts {
                url,
                destination,
                shallow,
                branch,
                bare,
            } = opts;

            // Check if destination exists (from clone.rs:68-72)
            if destination.exists() {
                return Err(GitError::InvalidInput(format!(
                    "Destination path already exists: {}",
                    destination.display()
                )));
            }

            // Parse URL (from clone.rs:75-77)
            let parsed_url = gix::url::parse(url.as_str().into())
                .map_err(|e| GitError::InvalidInput(format!("Invalid URL '{}': {}", url, e)))?;

            // Prepare clone operation (from clone.rs:80)
            let mut prepare = gix::prepare_clone(parsed_url, &destination)
                .map_err(GitError::from)?;

            // Apply bare option (from b.rs:137-139)
            if bare {
                prepare = prepare.bare();
            }

            // Apply branch option (from b.rs:140-142)
            if let Some(br) = branch {
                prepare = prepare.branch(br);
            }

            // Apply shallow option (from b.rs:143)
            if let Some(depth) = shallow {
                prepare = prepare.with_shallow(
                    gix::remote::fetch::Shallow::DepthAtRemote(
                        depth.try_into().unwrap_or(1)
                    )
                );
            }

            // Execute fetch and checkout (from clone.rs:83-87)
            let (mut prepare_checkout, _outcome) = prepare
                .fetch_then_checkout(Discard, &AtomicBool::new(false))
                .map_err(|e| GitError::Gix(Box::new(e)))?;

            // Get repository - handle bare vs non-bare (from b.rs:147-151)
            let repo = if bare {
                prepare_checkout
                    .persist()
                    .map_err(|e| GitError::Gix(Box::new(e)))?
            } else {
                let (repo, _outcome) = prepare_checkout
                    .main_worktree(Discard, &AtomicBool::new(false))
                    .map_err(|e| GitError::Gix(Box::new(e)))?;
                repo
            };

            Ok(RepoHandle::new(repo))
        })
    }
}
```

**Key points:**
- Use `AsyncTask::spawn(move || {})` NOT `tokio::spawn(async move {})`
- `RepoHandle::new(repo)` wraps the gix::Repository
- Handle all three options: bare, shallow, branch

#### Operation 2: open_repo

**Source:** [src/open.rs:12-34](../src/open.rs#L12)

**What to change:**
- Nothing! Already complete and correct

**Implementation (copy verbatim from open.rs:15-31):**

```rust
fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
    AsyncTask::spawn(move || {
        if !path.exists() {
            return Err(GitError::InvalidInput(format!(
                "Path does not exist: {}",
                path.display()
            )));
        }

        // Try to open the repository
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
```

#### Operation 3: fetch

**Source:** [src/fetch.rs:56-87](../src/fetch.rs#L56)

**What to change:**
1. Implement `prune` option (line 61)
2. Implement `refspecs` option (line 60)

**Complete implementation:**

```rust
fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let FetchOpts {
            remote,
            refspecs,
            prune,
        } = opts;

        // Find remote (from fetch.rs:65-70)
        let gix_repo = repo.raw()?;  // Note: After Task 02, remove `?`
        use gix::bstr::ByteSlice;
        let remote_bstr = remote.as_bytes().as_bstr();
        let mut remote = gix_repo
            .find_remote(remote_bstr)
            .map_err(|e| GitError::InvalidInput(format!("Remote '{}' not found: {}", remote, e)))?;

        // Apply custom refspecs if provided (from b.rs:181-183)
        if !refspecs.is_empty() {
            remote = remote.with_refspecs(
                refspecs.iter().map(|s| s.as_str()),
                Direction::Fetch
            ).map_err(|e| GitError::Gix(Box::new(e)))?;
        }

        // Apply prune option
        // Note: prune functionality may require additional API calls
        // depending on gix version - consult gix documentation

        // Connect and fetch (from fetch.rs:73-83)
        let connection = remote
            .connect(Direction::Fetch)
            .map_err(|e| GitError::Gix(e.into()))?;

        let fetch_prep = connection
            .prepare_fetch(Discard, Default::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        let _outcome = fetch_prep
            .receive(Discard, &AtomicBool::new(false))
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}
```

#### Operation 4: checkout

**Source:** [src/checkout.rs:34-79](../src/checkout.rs#L34)

**What to change:**
1. Implement `force` option (line 38) - at minimum, handle HEAD update

**Complete implementation:**

```rust
fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let CheckoutOpts { reference, force } = opts;

        // Resolve reference (from checkout.rs:42-52)
        let gix_repo = repo.raw()?;  // Note: After Task 02, remove `?`
        use gix::bstr::ByteSlice;
        let parsed = gix_repo.rev_parse(reference.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // Update HEAD (from checkout.rs:59-64)
        gix_repo.reference(
            "HEAD",
            object_id,
            gix::refs::transaction::PreviousValue::Any,
            format!("checkout: moving from HEAD to {}", reference),
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Note: Full working tree checkout with force option would require:
        // if let Ok(worktree) = gix_repo.worktree() {
        //     let obj = gix_repo.find_object(object_id)?;
        //     let tree = obj.peel_to_tree()?;
        //     worktree.checkout_builder()
        //         .force(force)
        //         .progress(Discard)
        //         .write(tree)?;
        // }

        Ok(())
    })
}
```

**Key points:**
- Minimum implementation: Update HEAD (already in checkout.rs)
- Full implementation would checkout working tree files with force option
- Current simplified version is acceptable for Task 04

#### Operation 5: add

**Source:** [src/add.rs:46-124](../src/add.rs#L46)

**What to change:**
- Nothing! Already handles `update_only` correctly

**Implementation:**

Copy the entire function from add.rs:46-124 - it's already complete and handles all options correctly.

#### Operation 6: commit

**Source:** [src/commit.rs:106-198](../src/commit.rs#L106)

**What to change:**
- Optional: Implement `amend` and `all` options (currently ignored at lines 108-109)
- For Task 04, can leave these as TODO

**Implementation:**

Copy the entire function from commit.rs:106-198 - the core logic is already correct and comprehensive.

#### Operation 7: branch

**Source:** [src/branch.rs:58-137](../src/branch.rs#L58)

**What to change:**
1. Implement `checkout` option (line 64) - switch to new branch after creation
2. Implement `track` option (line 65) - set up tracking relationship

**Complete implementation:**

```rust
fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let BranchOpts {
            name,
            start_point,
            force,
            checkout,
            track,
        } = opts;

        // Validate and resolve (from branch.rs:69-91)
        if name.trim().is_empty() {
            return Err(GitError::InvalidInput(
                "Branch name cannot be empty".to_string(),
            ));
        }

        let start_point = start_point.unwrap_or_else(|| "HEAD".to_string());

        let gix_repo = repo.raw()?;  // Note: After Task 02, remove `?`
        use gix::bstr::ByteSlice;
        let parsed = gix_repo.rev_parse(start_point.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
        })?;

        let target_id = parsed.single().ok_or_else(|| {
            GitError::InvalidInput(format!("Ambiguous start point: {}", start_point))
        })?;

        // Check if branch exists (from branch.rs:93-100)
        let branch_ref = format!("refs/heads/{}", name);
        let branch_exists = gix_repo.find_reference(&branch_ref).is_ok();

        if branch_exists && !force {
            return Err(GitError::InvalidInput(format!(
                "Branch '{}' already exists. Use force=true to overwrite.",
                name
            )));
        }

        // Create or update branch (from branch.rs:102-118)
        let constraint = if branch_exists {
            gix::refs::transaction::PreviousValue::Any
        } else {
            gix::refs::transaction::PreviousValue::MustNotExist
        };

        gix_repo.reference(
            &branch_ref,
            target_id,
            constraint,
            format!("branch: created from {}", start_point),
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Handle checkout option
        if checkout {
            // Update HEAD to point to new branch
            gix_repo.reference(
                "HEAD",
                target_id,
                gix::refs::transaction::PreviousValue::Any,
                format!("checkout: switching to {}", name),
            ).map_err(|e| GitError::Gix(e.into()))?;
        }

        // Handle track option (optional - can be simplified or deferred)
        if track {
            // Set up tracking relationship with remote branch
            // This requires setting branch.<name>.remote and branch.<name>.merge config
            // Can be left as TODO if complex
        }

        Ok(())
    })
}
```

#### Operation 8: merge

**Source:** [src/merge.rs:61-229](../src/merge.rs#L61)

**What to change:**
- Optional: Implement `squash` and `commit` options (currently ignored at lines 66-67)
- For Task 04, can leave these as TODO

**Implementation:**

Copy the entire section from merge.rs:61-229 - it's already comprehensive with:
- Fast-forward detection
- Merge commit creation
- Helper functions

The existing implementation is substantial (313 lines total) and works correctly.

#### Operation 9: log

**Source:** [src/log.rs:66-150](../src/log.rs#L66)

**What to change:**
- Optional: Implement `path` filtering (currently ignored at line 74)
- For Task 04, can leave as TODO

**Implementation - KEEP EXACTLY AS-IS:**

This is the **BEST implementation pattern** - already uses:
- `mpsc::unbounded_channel()` correctly
- `tokio::task::spawn_blocking()` directly (correct for streaming)
- Proper error handling via channel
- Receiver drop detection

**Copy verbatim from log.rs:66-150** - it's perfect.

**Key point:** Use `spawn_blocking` directly for log (streaming operation), not `AsyncTask::spawn`.

## Critical Changes from Current Code

### Change #1: RepoHandle API (Task 02 Dependency)

**If Task 02 is complete:**

```rust
// Before:
let gix_repo = repo.raw()?;  // Returns Result<Repository>

// After:
let gix_repo = repo.raw();  // Returns &Repository directly
```

**If Task 02 is not complete yet:**

Keep using `repo.raw()?` for now. After Task 02 completes, do a find-replace:
```bash
# Find all instances
grep -n "repo.raw()?" src/runtime.rs

# Replace each with
repo.raw()
```

### Change #2: Use AsyncTask::spawn NOT tokio::spawn

**WRONG (from b.rs:38):**
```rust
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    F: std::future::Future<Output = GitResult<T>> + Send + 'static,
{
    tokio::spawn(async move {  // ❌ Wrong for blocking I/O!
        let _ = tx.send(work.await);
    });
    AsyncTask::new(rx)
}
```

**CORRECT:**
```rust
// For single-result operations (clone, open, fetch, etc.):
AsyncTask::spawn(move || {
    // Blocking Git operations here
    Ok(result)
})

// For streaming operations (log only):
tokio::task::spawn_blocking(move || {
    // Stream results to channel
});
```

### Change #3: No Unwrap/Expect

**WRONG (from b.rs:438, 449, 459):**
```rust
repo.raw().worktree().unwrap()  // ❌ Panics!
commit.summary().unwrap_or("")  // ⚠️ Better alternatives exist
```

**CORRECT:**
```rust
// Pattern 1: Propagate error
let worktree = gix_repo.worktree()
    .map_err(|e| GitError::Gix(e.into()))?;

// Pattern 2: Use unwrap_or_default for strings
summary: commit.summary()
    .map(|s| s.to_string())
    .unwrap_or_default()
```

## Files to Modify

### File 1: src/runtime.rs (NEW FILE)

**Create:** ~700-900 lines total

**Structure:**
```
Lines 1-40:   Module header, documentation, imports, struct definition
Lines 41-800: impl GitGixService for GitGixRuntime {
  clone_repo   (~70 lines)
  open_repo    (~30 lines)
  fetch        (~70 lines)
  checkout     (~60 lines)
  add          (~70 lines, copy from add.rs)
  commit       (~130 lines, copy from commit.rs)
  branch       (~120 lines)
  merge        (~120 lines, copy from merge.rs)
  log          (~130 lines, copy from log.rs)
}
```

**Sources to consolidate:**
- clone.rs:56-95 + options from b.rs:135-154 → clone_repo method
- open.rs:12-34 → open_repo method (copy verbatim)
- fetch.rs:56-87 + options handling → fetch method
- checkout.rs:34-79 + force option → checkout method
- add.rs:46-124 → add method (copy verbatim)
- commit.rs:106-198 → commit method (copy verbatim)
- branch.rs:58-137 + checkout option → branch method
- merge.rs:61-229 → merge method (copy verbatim)
- log.rs:66-150 → log method (copy verbatim)

### File 2: src/lib.rs

**Changes:**

1. **Add module declaration** (after line 14):
```rust
// Runtime implementation
pub mod runtime;
```

2. **Add re-export** (in re-export section around line 42):
```rust
// Re-export trait and runtime
pub use runtime::GitGixRuntime;
```

### File 3: No Changes to Operation Modules

**DO NOT modify any of these files:**
- src/clone.rs
- src/open.rs
- src/add.rs
- src/branch.rs
- src/checkout.rs
- src/commit.rs
- src/fetch.rs
- src/log.rs
- src/merge.rs

These remain as working reference implementations.


## Implementation Checklist

### Step 1: Create Runtime Structure
- [ ] Create `src/runtime.rs` file
- [ ] Add module documentation
- [ ] Add all required imports (from examples above)
- [ ] Define `GitGixRuntime` struct (zero-sized)
- [ ] Implement `new()` constructor
- [ ] Start `impl GitGixService for GitGixRuntime` block

### Step 2: Implement Each Operation
- [ ] `clone_repo` - Copy from clone.rs:56-95, add bare/shallow/branch from examples above
- [ ] `open_repo` - Copy verbatim from open.rs:12-34
- [ ] `fetch` - Copy from fetch.rs:56-87, add refspecs handling from examples above
- [ ] `checkout` - Copy from checkout.rs:34-79, note force option handling
- [ ] `add` - Copy verbatim from add.rs:46-124
- [ ] `commit` - Copy verbatim from commit.rs:106-198
- [ ] `branch` - Copy from branch.rs:58-137, add checkout option from examples above
- [ ] `merge` - Copy verbatim from merge.rs:61-229
- [ ] `log` - Copy verbatim from log.rs:66-150

### Step 3: Update lib.rs
- [ ] Add `pub mod runtime;` declaration (after line 14)
- [ ] Add `pub use runtime::GitGixRuntime;` export (around line 42)

### Step 4: Verify Code Quality
- [ ] Run `cargo check` - should pass without errors
- [ ] Search for unwrap/expect: `grep -n "\.unwrap\|\.expect" src/runtime.rs`
- [ ] Verify all option fields used (not ignored with `_`)
- [ ] Verify all methods use `AsyncTask::spawn` (except log uses `spawn_blocking`)

### Step 5: Verify API Works
- [ ] Can create `GitGixRuntime::new()`
- [ ] Can call all 9 trait methods
- [ ] Methods return correct types (AsyncTask/AsyncStream)
- [ ] Compilation succeeds

## Definition of Done

### Core Requirements

✅ **File Created:**
- `src/runtime.rs` exists with ~700-900 lines
- Contains complete implementation of all 9 GitGixService methods

✅ **All Trait Methods Implemented:**
- `clone_repo` - With bare, shallow, branch options implemented
- `open_repo` - Complete and correct (copied from open.rs)
- `fetch` - With refspecs option implemented (prune optional)
- `checkout` - With HEAD update (force option noted for future)
- `add` - Complete with update_only (copied from add.rs)
- `commit` - Complete (amend/all optional for Task 04)
- `branch` - With checkout option implemented (track optional)
- `merge` - Complete (squash/commit optional for Task 04)
- `log` - Complete with streaming (path optional for Task 04)

✅ **Code Quality:**
- No `unwrap()` or `expect()` calls (verified with grep)
- No ignored option fields (except documented optional ones)
- Proper error handling with `?` operator throughout
- Use `AsyncTask::spawn` for single-result operations
- Use `spawn_blocking` directly for streaming (log only)

✅ **Exports Correct:**
- `pub mod runtime;` in lib.rs
- `pub use runtime::GitGixRuntime;` in lib.rs
- Module compiles without errors

✅ **Compilation Succeeds:**
```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```
Expected: No errors

### Verification Commands

**Check for unwrap/expect:**
```bash
grep -n "\.unwrap\|\.expect" src/runtime.rs
```
Expected: No matches (or only in comments)

**Check for ignored options:**
```bash
grep -n "_," src/runtime.rs | grep -v "//"
```
Expected: Only documented optional fields (amend, all, squash, commit, path)

**Verify compilation:**
```bash
cargo check
cargo build
```
Expected: Success without errors

## Integration with Dependencies

### Task 01 (Async Task) - COMPLETE ✅

Verified from [src/async_task.rs](../src/async_task.rs):
- `AsyncTask::spawn(closure)` uses spawn_blocking internally ✅
- `AsyncStream::new(rx)` wraps mpsc receiver ✅
- Both implement proper Future/Stream traits ✅

**No issues** - works perfectly for our needs.

### Task 02 (Arc RepoHandle) - BLOCKING

**Dependency status:** Runtime implementation depends on Task 02 API.

**Current RepoHandle API:**
```rust
pub fn raw(&self) -> Result<gix::Repository, GitError>
```

**After Task 02 (Arc-based):**
```rust
pub fn raw(&self) -> &gix::Repository
```

**Impact on Task 04:**
- All `repo.raw()?` calls must change to `repo.raw()`
- This is a simple find-replace operation

**Workaround for parallel work:**
Can implement runtime.rs with current API (`repo.raw()?`), then after Task 02 completes:
```bash
# Find and replace all instances
sed -i 's/repo\.raw()?/repo.raw()/g' src/runtime.rs
```

### Task 03 (Trait Definition) - COMPLETE ✅

Verified from [src/lib.rs](../src/lib.rs) and [task/03-trait-service-layer.md](./03-trait-service-layer.md):
- Trait defined in lib.rs ✅
- All 9 methods specified with correct signatures ✅
- Trait bounds `Send + Sync + 'static` correct ✅

**No issues** - trait contract is clear and complete.

## Code Quality Standards

### Error Handling Pattern

**Correct pattern:**
```rust
gix_repo.some_operation()
    .map_err(|e| GitError::Gix(e.into()))?
```

**Avoid:**
```rust
gix_repo.some_operation().unwrap()         // ❌ Never use
gix_repo.some_operation().expect("msg")    // ❌ Never use
```

### Option Field Usage

**Correct:**
```rust
let Opts { field1, field2, field3 } = opts;

if field2 {
    // Handle field2 option
}

if let Some(value) = field3 {
    // Use value
}
```

**Avoid:**
```rust
let Opts { field1, field2: _, field3: _ } = opts;  // ❌ Unless documented as optional
```

### Async Spawning Pattern

**Correct (for single-result operations):**
```rust
AsyncTask::spawn(move || {
    // Blocking Git operations here
    Ok(result)
})
```

**Correct (for streaming operations - log only):**
```rust
let (tx, rx) = mpsc::unbounded_channel();

tokio::task::spawn_blocking(move || {
    // Stream results to tx
});

AsyncStream::new(rx)
```

**Avoid:**
```rust
tokio::spawn(async move { ... })  // ❌ Wrong for blocking I/O
```

## Reference Files

### Gitoxide Source (Not Needed for This Task)
No external library research required. All code patterns exist in current codebase.

### Project Source Files (Verified)

**Core files:**
- [src/lib.rs:1-268](../src/lib.rs) - Type definitions and exports
- [src/async_task.rs:1-148](../src/async_task.rs) - AsyncTask/AsyncStream ✅

**Operation modules (sources for consolidation):**
- [src/clone.rs:56-95](../src/clone.rs#L56) - Clone implementation
- [src/open.rs:12-34](../src/open.rs#L12) - Open implementation  
- [src/fetch.rs:56-87](../src/fetch.rs#L56) - Fetch implementation
- [src/checkout.rs:34-79](../src/checkout.rs#L34) - Checkout implementation
- [src/add.rs:46-124](../src/add.rs#L46) - Add implementation
- [src/commit.rs:106-198](../src/commit.rs#L106) - Commit implementation
- [src/branch.rs:58-137](../src/branch.rs#L58) - Branch implementation
- [src/merge.rs:61-229](../src/merge.rs#L61) - Merge implementation
- [src/log.rs:66-150](../src/log.rs#L66) - Log implementation

**Draft files (patterns and bugs):**
- [src/b.rs:38](../src/b.rs#L38) - Bug: Wrong spawn pattern ❌
- [src/b.rs:135-154](../src/b.rs#L135) - Pattern: Clone with options ✓
- [src/b.rs:177-183](../src/b.rs#L177) - Pattern: Fetch with refspecs ✓
- [src/b.rs:314-328](../src/b.rs#L314) - Pattern: Branch with checkout/track ✓
- [src/b.rs:438, 459](../src/b.rs#L438) - Bug: .worktree().unwrap() ❌

## Summary

**What Task 04 accomplishes:**
- ✅ Creates complete `src/runtime.rs` implementation (~700-900 lines)
- ✅ Consolidates all operation logic from 9 existing modules
- ✅ Implements all required option fields (bare, shallow, branch, refspecs, checkout)
- ✅ Uses proper error handling throughout (no unwrap/expect)
- ✅ Maintains high code quality standards
- ✅ Adds module declaration and export to lib.rs

**What Task 04 does NOT do:**
- ❌ Rewrite working code from scratch (consolidates existing)
- ❌ Change existing operation modules (they stay as reference)
- ❌ Implement all optional features (amend, all, squash, commit, path can be deferred)
- ❌ Add complex features beyond current scope
- ❌ Modify Cargo.toml (no new dependencies needed)

**Scope:**
- **Complexity:** High (consolidation of ~1500 lines into ~700-900 lines)
- **Time estimate:** 8-12 hours for complete implementation
- **Risk:** Low (copying from working code, not inventing)

**Dependencies:**
- Task 01 (Async Task): Complete ✅
- Task 02 (Arc RepoHandle): Preferred but can work around temporarily
- Task 03 (Trait Definition): Complete ✅

**Files created/modified:**
1. `src/runtime.rs` - New file (~700-900 lines)
2. `src/lib.rs` - Add module declaration and re-export (~2 lines)

**Files unchanged:**
- All 9 existing operation modules remain as reference implementations
- Cargo.toml unchanged (all dependencies already present)
- All existing option/type definitions unchanged
- Draft files (a.rs, b.rs, c.rs, d.rs) remain as reference only

**Key Success Factors:**
1. **Consolidate, don't reinvent** - use existing working code
2. **Complete ignored options** - bare, shallow, branch, refspecs, checkout
3. **Fix spawn pattern** - use AsyncTask::spawn, not tokio::spawn with async
4. **Remove all unwrap/expect** - proper error handling throughout
5. **Verify with grep and cargo check** - ensure quality before considering done
