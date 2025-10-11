# TODO: Fix All Errors and Warnings - Detailed Implementation Guide

## Root Cause Analysis

**Primary Issue:** [`src/lib.rs:133`](../src/lib.rs#L133) - `RepoHandle::raw()` returns `Result<gix::Repository, GitError>`, not `gix::Repository` directly.

```rust
// Current implementation
pub fn raw(&self) -> Result<gix::Repository, GitError> {
    gix::open(&self.path).map_err(GitError::from)
}
```

**Impact:** All code using `repo.raw().method()` must use `repo.raw()?.method()` instead.

**Secondary Issue:** gix 0.73 API changes from previous versions. Research from [gitoxide v0.73.0](./tmp/gitoxide):
- `Target::Peeled` → `Target::Object` ([gix-ref/src/lib.rs:201](./tmp/gitoxide/gix-ref/src/lib.rs#L201))
- `RefLog::AndRefLogId` → `RefLog::AndReference` ([gix-ref/src/transaction/mod.rs:128](./tmp/gitoxide/gix-ref/src/transaction/mod.rs#L128))
- `LogChange` requires `force_create_reflog: bool` field ([gix-ref/src/transaction/mod.rs:25](./tmp/gitoxide/gix-ref/src/transaction/mod.rs#L25))
- `fetch_then_checkout()` → `fetch_only()` ([gix/src/clone/fetch/mod.rs:55](./tmp/gitoxide/gix/src/clone/fetch/mod.rs#L55))
- `DateTime<Utc>` doesn't implement `From<gix::date::Time>` - needs manual conversion

## Error Summary

- **54 Errors Total**
- **2 Warnings Total**

## Fix Patterns

### Pattern 1: Add `?` Operator After `raw()`

**Before:**
```rust
let something = repo.raw().method()
```

**After:**
```rust
let gix_repo = repo.raw()?;
let something = gix_repo.method()
```

### Pattern 2: Update LogChange Structure

**Before:**
```rust
log: gix::refs::transaction::LogChange {
    message: format!("...").into(),
    mode: gix::refs::transaction::RefLog::AndRefLogId,  // ❌ Wrong variant
}
```

**After:**
```rust
log: gix::refs::transaction::LogChange {
    message: format!("...").into(),
    mode: gix::refs::transaction::RefLog::AndReference,  // ✅ Correct variant
    force_create_reflog: false,  // ✅ Required field
}
```

### Pattern 3: Update Target Enum

**Before:**
```rust
new: gix::refs::Target::Peeled(commit_id),  // ❌ Peeled doesn't exist
```

**After:**
```rust
new: gix::refs::Target::Object(commit_id),  // ✅ Object is correct
```

### Pattern 4: Convert gix::date::Time to DateTime<Utc>

**Before:**
```rust
time: DateTime::<Utc>::from(sig.time),  // ❌ No From impl
```

**After:**
```rust
use chrono::TimeZone;
let timestamp = sig.time.seconds;
let time = Utc.timestamp_opt(timestamp, 0)
    .single()
    .unwrap_or_else(Utc::now);
// Use time variable
```

### Pattern 5: Convert Path to BStr for gix APIs

**Before:**
```rust
index.entry_by_path(path)  // ❌ path is &Path, expects &BStr
```

**After:**
```rust
use gix::bstr::ByteSlice;
let path_bstr = path.as_os_str().as_encoded_bytes().as_bstr();
index.entry_by_path(path_bstr)
```

## File-by-File Fix Instructions

### File 1: [`src/add.rs`](../src/add.rs) - 3 Errors

**Line 59:** Extract `gix_repo` once
```rust
// Add after line 58
let gix_repo = repo.raw()?;
```

**Lines 103-104:** Convert Path to BStr and handle Option correctly
```rust
// Replace lines 103-104
use gix::bstr::ByteSlice;
let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();

if update_only {
    if index.entry_by_path(path_bstr).is_none() {
        return Err(GitError::InvalidInput(format!(
            "Path not in index (update-only mode): {}",
            relative_path.display()
        )));
    }
}
```

**Line 108:** Add Options argument to `write()`
```rust
// Replace line 108
index.write(Default::default()).map_err(|e| GitError::Gix(e.into()))?;
```

### File 2: [`src/branch.rs`](../src/branch.rs) - 9 Errors

**Lines 75-88:** Extract gix_repo and add `?`
```rust
// Replace lines 75-88
let start_point = start_point.unwrap_or_else(|| "HEAD".to_string());

let gix_repo = repo.raw()?;
let parsed = gix_repo.rev_parse(&start_point).map_err(|e| {
    GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
})?;

let target_id = parsed.single().map_err(|_| {
    GitError::InvalidInput(format!("Ambiguous start point: {}", start_point))
})?;

let branch_ref = format!("refs/heads/{}", name);
let branch_exists = gix_repo.find_reference(&branch_ref).is_ok();
```

**Lines 100-112:** Fix refs access and update LogChange/Target
```rust
// Replace lines 100-112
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
```

### File 3: [`src/checkout.rs`](../src/checkout.rs) - 5 Errors

**Lines 42-56:** Extract gix_repo and add `?`
```rust
// Replace lines 42-56
let gix_repo = repo.raw()?;
let parsed = gix_repo.rev_parse(&reference).map_err(|e| {
    GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
})?;

let object_id = parsed
    .single()
    .map_err(|_| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

let mut transaction = gix_repo
    .refs
    .transaction()
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Lines 64-69:** Fix LogChange and Target
```rust
// Replace lines 64-69
log: gix::refs::transaction::LogChange {
    message: format!("checkout: moving from HEAD to {}", reference).into(),
    mode: gix::refs::transaction::RefLog::AndReference,
    force_create_reflog: false,
},
expected: gix::refs::transaction::PreviousValue::Any,
new: gix::refs::Target::Object(object_id),
```

### File 4: [`src/clone.rs`](../src/clone.rs) - 1 Error

**Line 84:** Change `fetch_then_checkout` to `fetch_only`
```rust
// Replace line 84
let (mut checkout, _outcome) = prepare
    .fetch_only(Discard, &AtomicBool::new(false))
    .map_err(GitError::from)?;
```

### File 5: [`src/commit.rs`](../src/commit.rs) - 3 Errors

**Line 48:** Fix DateTime conversion in From impl
```rust
// Replace lines 43-50 (the entire From impl)
impl From<gix::actor::Signature> for Signature {
    fn from(sig: gix::actor::Signature) -> Self {
        use chrono::TimeZone;
        let timestamp = sig.time.seconds;
        let time = Utc.timestamp_opt(timestamp, 0)
            .single()
            .unwrap_or_else(Utc::now);
        
        Self {
            name: sig.name.to_string(),
            email: sig.email.to_string(),
            time,
        }
    }
}
```

**Lines 119-135:** Extract gix_repo once
```rust
// Add after line 121
let gix_repo = repo.raw()?;

// Update line 126
let index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;

// Update lines 132-135
let head_commit = gix_repo.head().ok().and_then(|head| {
    head.peel_to_commit_in_place(&gix_repo.objects)
        .ok()
        .map(|c| c.id)
});
```

**Lines 145 & 161:** Use gix_repo for config_snapshot
```rust
// Replace line 145-147
gix_repo
    .config_snapshot()
    .author()
    .map_err(|e| GitError::Gix(e.into()))?

// Replace line 161-164
gix_repo
    .config_snapshot()
    .committer()
    .unwrap_or(author_sig.clone())
```

**Line 172:** Use gix_repo for commit
```rust
// Replace lines 169-175
let commit_id = gix_repo
    .commit(
        &message,
        tree_id,
        parents.iter().copied(),
        author_sig,
        committer_sig,
    )
    .map_err(|e| GitError::Gix(e.into()))?;
```

### File 6: [`src/fetch.rs`](../src/fetch.rs) - 1 Error

**Lines 63-66:** Extract gix_repo
```rust
// Replace lines 63-66
let gix_repo = repo.raw()?;
let remote = gix_repo
    .find_remote(&remote)
    .map_err(|e| GitError::InvalidInput(format!("Remote '{}' not found: {}", remote, e)))?;
```

### File 7: [`src/log.rs`](../src/log.rs) - 4 Errors

**Lines 77-82:** Extract gix_repo for rev_walk
```rust
// Replace lines 77-82
let gix_repo = repo.raw()?;
let mut rev_walk = match gix_repo.rev_walk([gix_repo.head_id()]) {
    Ok(walker) => walker,
    Err(e) => {
        let _ = tx.send(Err(GitError::Gix(e.into())));
        return;
    }
};
```

**Lines 94-96:** Use gix_repo for find_object
```rust
// Replace lines 94-96
match gix_repo
    .find_object(commit_id)
    .and_then(|obj| obj.into_commit())
```

**Line 103:** Already handled by Signature::from fix in commit.rs

### File 8: [`src/merge.rs`](../src/merge.rs) - 19 Errors

**Lines 78-105:** Extract gix_repo at start
```rust
// Add after line 68
let gix_repo = repo.raw()?;

// Update all repo.raw() calls to use gix_repo
// Lines 80-83, 95-101
```

**Lines 138-151:** Fix refs, LogChange, Target
```rust
// Replace lines 138-151  
let mut transaction = gix_repo
    .refs
    .transaction()
    .map_err(|e| GitError::Gix(e.into()))?;

transaction
    .change_ref(
        "HEAD",
        gix::refs::transaction::Change::Update {
            log: gix::refs::transaction::LogChange {
                message: "fast-forward".into(),
                mode: gix::refs::transaction::RefLog::AndReference,
                force_create_reflog: false,
            },
            expected: gix::refs::transaction::PreviousValue::Any,
            new: gix::refs::Target::Object(target_commit),
        },
    )
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Lines 177, 186, 196:** Use gix_repo
```rust
// Update all remaining repo.raw() to gix_repo
```

**Lines 208-221:** Fix refs, LogChange, Target
```rust
// Same pattern as lines 138-151 fix
```

**Line 128:** Prefix unused parameter with underscore
```rust
fn is_ancestor(_repo: &RepoHandle, ancestor: CommitId, descendant: CommitId) -> GitResult<bool> {
```

### File 9: [`src/lib.rs`](../src/lib.rs) - 3 Errors

**Line 184:** Use `rev_parse_single()` for cleaner code ([gix/src/repository/revision.rs:27](./tmp/gitoxide/gix/src/repository/revision.rs#L27))
```rust
// Replace lines 183-186 with cleaner API
let object = repo.rev_parse_single(spec)
    .map_err(|e| GitError::Parse(format!("Invalid revision spec '{}': {}", spec, e)))?
    .object()?;
```

**Alternative (also correct):**
```rust
// This works but is more verbose
let parsed = repo.rev_parse(spec).map_err(|e| {
    GitError::Parse(format!("Invalid revision spec '{}': {}", spec, e))
})?;

let object = parsed.single().map_err(|_| {
    GitError::Parse(format!("Ambiguous revision spec: {}", spec))
})?.object()?;
```

**Lines 197-198:** Remove non-existent RepositoryInfo fields
```rust
// Replace lines 195-200
Ok(RepositoryInfo {
    git_dir: self.path().to_path_buf(),
    work_dir: gix::open(&self.path()).ok()
        .and_then(|r| r.workdir().map(|p| p.to_path_buf())),
})
```

### File 10: [`src/open.rs`](../src/open.rs) - 1 Warning

**Line 147:** Replace deprecated method
```rust
// Replace line 147
work_dir: repo.workdir().map(|p| p.to_path_buf()),
```

## Definition of Done

Run `cargo check` and verify:
```bash
cd /Volumes/samsung_t9/projects/y/gitgix
cargo check
```

**Success Criteria:**
- ✅ 0 errors
- ✅ 0 warnings
- ✅ Output shows: `Finished 'dev' profile [unoptimized + debuginfo] target(s)`

## API Reference Citations

All APIs verified against actual gix source code (updated 2025-10-11):

- [gix-ref Target enum](./tmp/gitoxide/gix-ref/src/lib.rs#L199-L210) - **VERIFIED:** `Target::Object(ObjectId)` ✓
- [gix-ref RefLog enum](./tmp/gitoxide/gix-ref/src/transaction/mod.rs#L126-L131) - **VERIFIED:** `RefLog::AndReference` ✓
- [gix-ref LogChange struct](./tmp/gitoxide/gix-ref/src/transaction/mod.rs#L20-L30) - **VERIFIED:** `mode`, `force_create_reflog`, `message` fields ✓
- [gix clone fetch_only](./tmp/gitoxide/gix/src/clone/fetch/mod.rs#L68-L73) - **VERIFIED:** `PrepareFetch::fetch_only()` method exists ✓
- [gix Repository rev_parse](./tmp/gitoxide/gix/src/repository/revision.rs#L14-L23) - **VERIFIED:** `rev_parse()` returns `revision::Spec` ✓
- [gix Repository rev_parse_single](./tmp/gitoxide/gix/src/repository/revision.rs#L27-L33) - **VERIFIED:** `rev_parse_single()` convenience method ✓
- [gix-date Time struct](./tmp/gitoxide/gix-date/src/lib.rs#L21-L27) - **VERIFIED:** `seconds: i64`, `offset: i32` fields ✓
