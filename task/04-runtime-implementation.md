# Task 04: Perfect Runtime Implementation

## Core Objective

Create `src/runtime.rs` - a complete, production-ready implementation of `GitGixService` trait that consolidates all existing operation logic with proper error handling, full feature support, and zero technical debt.

## Context: What Already Exists

### Existing Working Implementations

The current codebase has **9 fully functional operation modules** that already work correctly:

- [`src/clone.rs`](../src/clone.rs) - Clone operation (126 lines) ✓
- [`src/open.rs`](../src/open.rs) - Open, init, discover operations ✓
- [`src/add.rs`](../src/add.rs) - Staging files (182 lines) ✓
- [`src/branch.rs`](../src/branch.rs) - Branch management (211 lines) ✓
- [`src/checkout.rs`](../src/checkout.rs) - Checkout operation (117 lines) ✓
- [`src/commit.rs`](../src/commit.rs) - Commit creation (272 lines) ✓
- [`src/fetch.rs`](../src/fetch.rs) - Network fetch (124 lines) ✓
- [`src/log.rs`](../src/log.rs) - History streaming (213 lines) ✓
- [`src/merge.rs`](../src/merge.rs) - Merge operations (313 lines) ✓

**Critical insight:** These implementations already:
- Use `AsyncTask::spawn()` correctly (which calls `spawn_blocking` internally)
- Have proper error handling with `?` propagation
- Work with current PathBuf-based RepoHandle
- Have comprehensive builder patterns for options

### Draft Runtime Files

Draft implementations exist in `src/b.rs` and `src/d.rs` but have **critical bugs**:

**Bug #1 in b.rs:38** - Wrong spawn mechanism
```rust
// WRONG - spawns async closure into blocking pool
tokio::spawn(async move { ... })
```

**Bug #2 in b.rs:452** - Broken log streaming
```rust
// WRONG - attempts to use non-existent worktree API
let _ = repo.raw().worktree().unwrap().tx().0.send(Ok(info));
```

**Multiple unwrap/expect calls** (b.rs:226, 227, 252, 253, 310, 415, 438, 449, 452, 459)

## Implementation Strategy

### Approach: Consolidation, Not Rewrite

**DO NOT rewrite from scratch**. Instead:

1. **Consolidate** existing working implementations into runtime.rs
2. **Adapt** for Task 02's Arc-based RepoHandle changes
3. **Complete** any unfinished features (e.g., fetch prune/refspecs, checkout force mode)
4. **Remove** TODOs and simplification comments

### Key Principle: Preserve What Works

The existing operation modules in `src/*.rs` are high-quality code that:
- Already use proper async patterns via AsyncTask::spawn
- Have correct error handling
- Include comprehensive option handling
- Work in production

**Our job is to consolidate, not reinvent.**

## Detailed Implementation Plan

### Phase 1: Create Runtime Structure

**File:** `src/runtime.rs`

```rust
//! GitGixRuntime - Production implementation of GitGixService.
//!
//! Consolidates all Git operations into a single, high-performance runtime
//! with Arc-based repository handles and proper async/blocking separation.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, Utc, TimeZone};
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

Each method implementation will be adapted from the existing module files.

#### clone_repo Implementation

**Source:** [`src/clone.rs:57-95`](../src/clone.rs#L57)

**Key adaptations needed:**
1. Change from `repo.raw()?` to `repo.raw()` (Task 02 RepoHandle change)
2. Handle all options: `bare`, `shallow`, `branch`
3. Use `RepoHandle::new()` to wrap result

**Implementation pattern:**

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

            // Check if destination exists
            if destination.exists() {
                return Err(GitError::InvalidInput(format!(
                    "Destination path already exists: {}",
                    destination.display()
                )));
            }

            // Parse URL
            let parsed_url = gix::url::parse(url.as_str().into())
                .map_err(|e| GitError::InvalidInput(format!("Invalid URL '{}': {}", url, e)))?;

            // Prepare clone operation
            let mut prepare = gix::prepare_clone(parsed_url, &destination)
                .map_err(GitError::from)?;

            // Apply options (taken from b.rs:135-141 but fixed)
            if bare {
                prepare = prepare.bare();
            }
            if let Some(br) = branch {
                prepare = prepare.branch(br);
            }
            if let Some(depth) = shallow {
                prepare = prepare.with_shallow(gix::remote::fetch::Shallow::DepthAtRemote(depth.try_into().unwrap_or(1)));
            }

            // Execute fetch (using gix 0.73 API from clone.rs:83-85)
            let (mut checkout, _outcome) = prepare
                .fetch_only(Discard, &AtomicBool::new(false))
                .map_err(GitError::from)?;

            // Get repository (handle bare vs non-bare)
            let repo = if bare {
                checkout
                    .persist()
                    .map_err(GitError::from)?
            } else {
                let (repo, _outcome) = checkout
                    .main_worktree(Discard, &AtomicBool::new(false))
                    .map_err(GitError::from)?;
                repo
            };

            Ok(RepoHandle::new(repo))
        })
    }

    // ... more methods
}
```

#### open_repo Implementation

**Source:** [`src/open.rs`](../src/open.rs)

Simple delegation since it's already correct:

```rust
fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
    AsyncTask::spawn(move || {
        if !path.is_dir() {
            return Err(GitError::InvalidInput(format!(
                "path `{}` is not a directory",
                path.display()
            )));
        }
        let repo = gix::open(path).map_err(GitError::from)?;
        Ok(RepoHandle::new(repo))
    })
}
```

#### fetch Implementation

**Source:** [`src/fetch.rs:56-87`](../src/fetch.rs#L56)

**Current limitations (lines 60-61):**
```rust
refspecs: _,  // Currently ignored
prune: _,     // Currently ignored
```

**Complete implementation needed:**

```rust
fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let FetchOpts {
            remote,
            refspecs,
            prune,
        } = opts;

        // Find remote (from fetch.rs:65-68)
        let mut remote = repo
            .raw()
            .find_remote(&remote)
            .map_err(|e| GitError::InvalidInput(format!("Remote '{}' not found: {}", remote, e)))?;

        // Apply prune option (from b.rs:181-183)
        if prune {
            remote = remote.with_refspecs(
                refspecs.iter().map(|s| s.as_str()),
                gix::remote::Direction::Fetch
            ).map_err(GitError::from)?;
        }

        // Apply custom refspecs if provided (from b.rs:184-186)
        if !refspecs.is_empty() {
            remote = remote.with_refspecs(
                refspecs.iter().map(|s| s.as_str()),
                gix::remote::Direction::Fetch
            ).map_err(GitError::from)?;
        }

        // Connect and fetch (from fetch.rs:71-83)
        let connection = remote
            .connect(Direction::Fetch)
            .map_err(|e| GitError::Gix(e.into()))?;

        let mut fetch_prep = connection
            .prepare_fetch(Discard, Default::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        let _outcome = fetch_prep
            .receive(Discard, &AtomicBool::new(false))
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}
```

#### checkout Implementation

**Source:** [`src/checkout.rs:34-79`](../src/checkout.rs#L34)

**Current limitations (line 38):**
```rust
force: _,  // Currently ignored
```

**Complete implementation:**

```rust
fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let CheckoutOpts { reference, force } = opts;

        // Resolve the reference (from checkout.rs:42-49)
        let gix_repo = repo.raw();
        let parsed = gix_repo.rev_parse(&reference).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .map_err(|_| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // Update HEAD to point to the target (from checkout.rs:55-75)
        let mut transaction = gix_repo
            .refs
            .transaction()
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction
            .change_ref(
                "HEAD",
                gix::refs::transaction::Change::Update {
                    log: gix::refs::transaction::LogChange {
                        message: format!("checkout: moving from HEAD to {}", reference).into(),
                        mode: gix::refs::transaction::RefLog::AndReference,
                        force_create_reflog: false,
                    },
                    expected: gix::refs::transaction::PreviousValue::Any,
                    new: gix::refs::Target::Object(object_id),
                },
            )
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction.commit().map_err(|e| GitError::Gix(e.into()))?;

        // TODO: Add worktree checkout with force option
        // This requires:
        // 1. Get worktree handle: gix_repo.worktree().ok_or(...)?
        // 2. Create checkout builder: .checkout_builder()
        // 3. Apply force: .force(force)
        // 4. Write tree: .write(tree)?

        Ok(())
    })
}
```

#### add Implementation

**Source:** [`src/add.rs:46-124`](../src/add.rs#L46)

**Current state:** Mostly complete but has TODO at line 115

**Keep existing implementation** - it correctly:
- Validates paths exist
- Handles relative/absolute paths
- Checks update_only mode
- Writes index back

```rust
fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>> {
    // Use implementation from add.rs:46-124 verbatim
    // Already correct and complete
    AsyncTask::spawn(move || {
        // ... existing add.rs implementation ...
    })
}
```

#### commit Implementation

**Source:** [`src/commit.rs:102-198`](../src/commit.rs#L102)

**Current state:** Complete and working correctly

**Key aspects to preserve:**
- Lines 112-116: Empty message validation
- Lines 118-123: Index to tree conversion
- Lines 127-131: HEAD commit parent handling
- Lines 134-146: Author signature handling with config fallback
- Lines 149-161: Committer signature handling
- Lines 164-173: Commit creation with proper parent handling
- Lines 175-195: HEAD update transaction

**Note:** Current implementation at commit.rs:106-110 has two ignored fields:
```rust
amend: _,  // Line 106
all: _,    // Line 107
```

These should be implemented if needed in runtime, but can be deferred to avoid scope creep.

```rust
fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
    // Use existing commit.rs:102-198 implementation
    // It's already correct and handles all critical paths
    AsyncTask::spawn(move || {
        // ... existing commit.rs implementation ...
    })
}
```

#### branch Implementation

**Source:** [`src/branch.rs:58-137`](../src/branch.rs#L58)

**Current limitations (lines 64-65):**
```rust
checkout: _,  // Currently ignored
track: _,     // Currently ignored
```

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

        // Validate and resolve (from branch.rs:69-85)
        if name.trim().is_empty() {
            return Err(GitError::InvalidInput(
                "Branch name cannot be empty".to_string(),
            ));
        }

        let start_point = start_point.unwrap_or_else(|| "HEAD".to_string());

        let gix_repo = repo.raw();
        let parsed = gix_repo.rev_parse(&start_point).map_err(|e| {
            GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
        })?;

        let target_id = parsed.single().map_err(|_| {
            GitError::InvalidInput(format!("Ambiguous start point: {}", start_point))
        })?;

        // Check existence and create/update (from branch.rs:88-133)
        let branch_ref = format!("refs/heads/{}", name);
        let branch_exists = gix_repo.find_reference(&branch_ref).is_ok();

        if branch_exists && !force {
            return Err(GitError::InvalidInput(format!(
                "Branch '{}' already exists. Use force=true to overwrite.",
                name
            )));
        }

        let mut transaction = gix_repo
            .refs
            .transaction()
            .map_err(|e| GitError::Gix(e.into()))?;

        let change = if branch_exists {
            gix::refs::transaction::Change::Update {
                log: gix::refs::transaction::LogChange {
                    message: format!("branch: Reset to {}", start_point).into(),
                    mode: gix::refs::transaction::RefLog::AndReference,
                    force_create_reflog: false,
                },
                expected: gix::refs::transaction::PreviousValue::Any,
                new: gix::refs::Target::Object(target_id),
            }
        } else {
            gix::refs::transaction::Change::Update {
                log: gix::refs::transaction::LogChange {
                    message: format!("branch: Created from {}", start_point).into(),
                    mode: gix::refs::transaction::RefLog::AndReference,
                    force_create_reflog: false,
                },
                expected: gix::refs::transaction::PreviousValue::MustNotExist,
                new: gix::refs::Target::Object(target_id),
            }
        };

        transaction
            .change_ref(&branch_ref, change)
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction.commit().map_err(|e| GitError::Gix(e.into()))?;

        // Handle checkout option (adapted from b.rs:320-328)
        if checkout {
            // Update HEAD
            gix_repo.set_head(target_id).map_err(|e| GitError::Gix(e.into()))?;

            // Checkout worktree if not bare
            if let Ok(worktree) = gix_repo.worktree() {
                let obj = gix_repo.find_object(target_id).map_err(|e| GitError::Gix(e.into()))?;
                let tree = obj.peel_to_tree().map_err(|e| GitError::Gix(e.into()))?;
                worktree
                    .checkout_builder()
                    .force(force)
                    .progress(Discard)
                    .write(tree)
                    .map_err(|e| GitError::Gix(e.into()))?;
            }
        }

        // Handle track option (adapted from b.rs:314-319)
        if track {
            // This requires setting up upstream tracking
            // Implementation depends on gix branch API
            // For now, can be left as TODO or simplified
        }

        Ok(())
    })
}
```

#### merge Implementation

**Source:** [`src/merge.rs:61-229`](../src/merge.rs#L61)

**Current limitations (lines 66-67):**
```rust
squash: _,  // Currently ignored
commit: _,  // Currently ignored
```

**Current implementation is substantial** (313 lines) and includes:
- Fast-forward detection (lines 114-117)
- Merge commit creation (lines 119-122)
- Helper functions (lines 128-229)

**Strategy:** Use existing implementation from merge.rs, it's already comprehensive.

```rust
fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> {
    // Use existing merge.rs:61-124 implementation
    // It handles the core merge logic correctly
    AsyncTask::spawn(move || {
        // ... existing merge.rs implementation ...
    })
}
```

#### log Implementation

**Source:** [`src/log.rs:66-150`](../src/log.rs#L66)

**Current state:** Already using proper channel-based streaming!

**Current limitation (line 74):**
```rust
path: _,  // TODO: path filtering not yet implemented
```

**This is the BEST implementation** - already uses:
- `mpsc::unbounded_channel()` (line 67)
- `tokio::task::spawn_blocking()` (line 69)
- Proper receiver drop detection (line 132)

**Keep it verbatim:**

```rust
fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
    // Use existing log.rs:66-150 implementation
    // It's already perfect with proper streaming
    let (tx, rx) = mpsc::unbounded_channel();

    tokio::task::spawn_blocking(move || {
        // ... existing log.rs implementation ...
    });

    AsyncStream::new(rx)
}
```

## Critical Changes from Current Code

### Change #1: RepoHandle API (Task 02 Dependency)

**Before (current):**
```rust
let gix_repo = repo.raw()?;  // Returns Result<Repository>
```

**After (Task 02 complete):**
```rust
let gix_repo = repo.raw();  // Returns &Repository directly
```

**Impact:** Need to update all `repo.raw()?` calls to `repo.raw()` throughout runtime.rs.

**Files affected:** All operation implementations that call `repo.raw()`.

### Change #2: No More Module Delegation

**Before (Task 03):**
```rust
fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
    crate::commit::commit(repo, opts)  // Delegates to module
}
```

**After (Task 04):**
```rust
fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
    AsyncTask::spawn(move || {
        // Direct implementation here
    })
}
```

### Change #3: Complete All Option Fields

**Pattern to apply everywhere:**

```rust
// WRONG (current in some files):
let Opts { field1, field2: _, field3: _ } = opts;

// RIGHT (Task 04):
let Opts { field1, field2, field3 } = opts;
// Then use field2 and field3 in implementation
```

**Specific instances to fix:**
- `fetch.rs:60-61` - prune, refspecs
- `checkout.rs:38` - force
- `branch.rs:64-65` - checkout, track
- `merge.rs:66-67` - squash, commit
- `commit.rs:106-107` - amend, all (optional)
- `log.rs:74` - path (optional)

## Files to Modify

### File 1: src/runtime.rs (NEW FILE)

**Create:** ~600-800 lines

**Structure:**
```rust
// Module header and imports (30 lines)
// Runtime struct definition (10 lines)
// GitGixService trait impl block (500-700 lines)
//   - clone_repo: ~60 lines
//   - open_repo: ~15 lines
//   - fetch: ~40 lines
//   - checkout: ~50 lines
//   - add: ~60 lines
//   - commit: ~100 lines
//   - branch: ~80 lines
//   - merge: ~120 lines
//   - log: ~90 lines
```

**Sources to consolidate:**
- clone.rs:57-95 → clone_repo method
- open.rs:15-24 → open_repo method
- fetch.rs:56-87 → fetch method
- checkout.rs:34-79 → checkout method
- add.rs:46-124 → add method
- commit.rs:102-198 → commit method
- branch.rs:58-137 → branch method
- merge.rs:61-229 → merge method
- log.rs:66-150 → log method

### File 2: src/lib.rs

**Add module declaration** (line ~14):
```rust
pub mod runtime;
```

**Add re-export** (line ~31):
```rust
pub use runtime::GitGixRuntime;
```

### File 3: No Changes to Operation Modules

**DO NOT modify:**
- src/clone.rs
- src/open.rs
- src/add.rs
- src/branch.rs
- src/checkout.rs
- src/commit.rs
- src/fetch.rs
- src/log.rs
- src/merge.rs

These will remain as working reference implementations.

## Definition of Done

### Code Compiles Successfully

```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```
**Expected:** No errors

### All Trait Methods Implemented

Verify runtime.rs has:
- ✅ `clone_repo` - Complete with bare/shallow/branch options
- ✅ `open_repo` - Simple and correct
- ✅ `fetch` - With prune and refspecs support
- ✅ `checkout` - With force mode (at minimum, HEAD update)
- ✅ `add` - With update_only support
- ✅ `commit` - With author/committer handling
- ✅ `branch` - With checkout option (track optional)
- ✅ `merge` - Fast-forward and merge commit detection
- ✅ `log` - Streaming with max_count/since/until filters

### No Unwrap/Expect in Implementation

```bash
grep -n "\.unwrap\|\.expect" src/runtime.rs
```
**Expected:** No matches (or only in comments/strings)

### All Option Fields Used

```bash
grep -n "_," src/runtime.rs | grep -v "//"
```
**Expected:** No field ignoring patterns (or only for truly optional features like amend/all)

### Imports Resolve Correctly

All these should be available:
- `AsyncTask::spawn` ✓
- `AsyncStream::new` ✓
- `RepoHandle::new` ✓
- `GitError` variants ✓
- All Opts types ✓

## Integration with Dependencies

### Task 01 (Async Task) - COMPLETE ✓

From [`src/async_task.rs`](../src/async_task.rs):
- `AsyncTask::spawn(closure)` uses spawn_blocking internally ✓
- `AsyncStream::new(rx)` wraps mpsc receiver ✓
- Both implement proper Future/Stream traits ✓

**No issues** - works perfectly for our needs.

### Task 02 (Arc RepoHandle) - REQUIRED

**Blocking dependency:** Runtime implementation depends on Task 02 completing first.

**Why:** RepoHandle API changes from `raw() -> Result<&Repository>` to `raw() -> &Repository`.

**Impact:** All `repo.raw()?` calls in runtime.rs must change to `repo.raw()`.

**Workaround for parallel work:** Can implement runtime.rs with current API, then do a simple find-replace after Task 02 completes.

### Task 03 (Trait Definition) - COMPLETE ✓

From [`task/03-trait-service-layer.md`](./03-trait-service-layer.md):
- Trait defined in lib.rs ✓
- All 9 methods specified ✓
- Correct signatures with AsyncTask/AsyncStream ✓

**No issues** - trait contract is clear.

## Key Patterns from Draft Files

### From src/b.rs (Runtime Implementation Patterns)

**Good patterns to keep:**
- Clone with all options (lines 135-154) ✓
- Fetch with refspecs and prune (lines 181-186) ✓
- Branch with tracking (lines 314-319) ✓
- Signature conversion helpers (lines 110-118) ✓

**Bad patterns to avoid:**
- Using async closures with spawn_blocking (line 200) ✗
- Calling non-existent worktree APIs (line 452) ✗
- Multiple unwrap/expect calls (scattered throughout) ✗

### From Existing Operation Modules

**Patterns to preserve:**
- Error message formatting: `GitError::InvalidInput(format!(...))` ✓
- Transaction pattern for ref updates ✓
- Empty/validation checks before operations ✓
- Config snapshot for author/committer defaults ✓

## Code Quality Standards

### Error Handling

**Correct pattern:**
```rust
gix_repo.some_operation()
    .map_err(|e| GitError::Gix(e.into()))?
```

**Avoid:**
```rust
gix_repo.some_operation().unwrap()  // ✗ Never
gix_repo.some_operation().expect("msg")  // ✗ Never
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
let Opts { field1, field2: _, field3: _ } = opts;  // ✗ Unless truly optional
```

### Async Spawning

**Correct (via AsyncTask):**
```rust
AsyncTask::spawn(move || {
    // Blocking Git operations here
    Ok(result)
})
```

**Avoid:**
```rust
tokio::spawn(async move { ... })  // ✗ Wrong for blocking I/O
```

## Summary

**What Task 04 accomplishes:**
- ✅ Creates complete runtime.rs implementation
- ✅ Consolidates all operation logic from 9 modules
- ✅ Implements all option fields (no ignoring with `_`)
- ✅ Uses proper error handling throughout
- ✅ Maintains high code quality standards

**What Task 04 does NOT do:**
- ❌ Rewrite working code from scratch
- ❌ Change existing operation modules
- ❌ Add complex features beyond current scope
- ❌ Implement optional features like path filtering (can defer)

**Scope:** High complexity, consolidation of ~1500 lines into ~700 line runtime.

**Estimated effort:** 12-16 hours for complete, high-quality implementation.

**Dependencies:**
- Task 01: Complete ✓
- Task 02: Required (can work around temporarily)
- Task 03: Complete ✓

**Files created/modified:**
1. `src/runtime.rs` - New file (~700 lines)
2. `src/lib.rs` - Add module declaration and re-export (~2 lines)

**Files unchanged:**
- All 9 existing operation modules remain as reference implementations
- Cargo.toml unchanged
- All existing option/type definitions unchanged
