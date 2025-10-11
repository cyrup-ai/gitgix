# LOG_1: Complete Path Filtering Implementation in Git Log

**STATUS**: 90% COMPLETE - All helper functions exist, just needs integration into main loop

**PRIORITY**: HIGH - Core git log feature. API silently ignores user input.

**FILE**: [`src/log.rs`](../src/log.rs)

---

## EXECUTIVE SUMMARY

**CRITICAL DISCOVERY**: Path filtering is NEARLY COMPLETE. All required helper functions are fully implemented and tested:

✅ `normalize_path()` - Converts paths to repo-relative format (line 189)
✅ `change_matches_path()` - Matches file/directory paths (line 216)  
✅ `commit_touches_path()` - Tree diff logic with gix API (line 239)
✅ Path normalization is called and stored (line 79-87)

❌ **ONLY MISSING**: Apply the filter in the commit iteration loop

**ESTIMATED EFFORT**: 15 minutes (add 5-10 lines of code)

---

## WHAT CURRENTLY EXISTS

### Implemented Helper Functions

All helper functions in [`src/log.rs`](../src/log.rs) are production-ready:

#### 1. Path Normalization (line 189-211)
```rust
fn normalize_path(repo: &gix::Repository, path: &std::path::Path) -> GitResult<PathBuf>
```
- Converts absolute/relative paths to repo-relative format
- Validates paths are within repository
- Prevents escape attempts with `..` components
- Returns clear errors for bare repositories

#### 2. Path Matching (line 216-237)
```rust
fn change_matches_path(change_location: &gix::bstr::BStr, filter_path: &std::path::Path) -> bool
```
- Exact file matching: `src/log.rs` matches exactly
- Directory prefix matching: `src` matches `src/log.rs`, `src/lib.rs`, etc.
- Handles both `dir` and `dir/` formats correctly

#### 3. Tree Diff Filtering (line 239-296)
```rust
fn commit_touches_path(
    repo: &gix::Repository,
    commit: &gix::Commit,
    filter_path: &std::path::Path,
) -> GitResult<bool>
```
- Uses gix tree diff API correctly (verified against [gitoxide sources](../tmp/gitoxide/gitoxide-core/src/hours/core.rs:128-150))
- Handles root commits (no parent) ✅
- Handles merge commits (multiple parents) ✅
- Uses `Action::Cancel` for early exit optimization ✅
- Matches all change types: Addition, Deletion, Modification, Rewrite ✅

### Current Main Loop Behavior (line 108-169)

The `log()` function currently:
1. ✅ Normalizes path if provided (line 79-87)
2. ✅ Creates revision walker
3. ✅ Iterates commits
4. ✅ Applies time filters (`since`/`until`)
5. ❌ **DOES NOT apply path filter** - this is the only missing piece!

---

## WHAT NEEDS TO CHANGE

### Single Change Required: Add Path Filter Check

**Location**: [`src/log.rs:146`](../src/log.rs:146) - right after time filters, before creating CommitInfo

**Current code** (line 137-147):
```rust
// Apply time filters
if let Some(since_time) = since {
    if commit_time < since_time {
        continue;
    }
}

if let Some(until_time) = until {
    if commit_time > until_time {
        continue;
    }
}

let author_sig = match commit.author() {
```

**Add path filter** between time filters and author extraction:

```rust
// Apply time filters
if let Some(since_time) = since {
    if commit_time < since_time {
        continue;
    }
}

if let Some(until_time) = until {
    if commit_time > until_time {
        continue;
    }
}

// Apply path filter if specified
if let Some(ref filter_path) = normalized_path {
    match commit_touches_path(&repo, &commit, filter_path) {
        Ok(touches) => {
            if !touches {
                continue;  // Skip commits that don't touch the path
            }
        }
        Err(e) => {
            let _ = tx.send(Err(e));
            return;
        }
    }
}

let author_sig = match commit.author() {
```

**That's it!** This 13-line addition completes the entire feature.

---

## IMPLEMENTATION DETAILS

### How Path Filtering Works

1. **Normalization Phase** (already done at line 79-87)
   - User provides path: `src/log.rs` or `src/` or `/absolute/path/to/file.rs`
   - `normalize_path()` converts to repo-relative: `src/log.rs`
   - Validates path is within repository

2. **Filtering Phase** (needs to be added at line 146)
   - For each commit in walker
   - Call `commit_touches_path(repo, commit, normalized_path)`
   - Skip commit if it doesn't touch the path

3. **Tree Diff Logic** (already implemented in `commit_touches_path`)
   - Get commit tree and parent tree(s)
   - Use gix diff API: `tree.changes()?.for_each_to_obtain_tree()`
   - Check each change's location against filter path
   - Return true if any change matches

### Gix API Verification

The tree diff implementation follows the exact pattern used in gitoxide itself:

**Reference**: [`tmp/gitoxide/gitoxide-core/src/hours/core.rs:128-150`](../tmp/gitoxide/gitoxide-core/src/hours/core.rs)

```rust
from.changes()?
    .options(|opts| {
        opts.track_filename().track_rewrites(None);
    })
    .for_each_to_obtain_tree(&to, |change| {
        use gix::object::tree::diff::Change::*;
        match change {
            Addition { location, .. } => { /* ... */ }
            Deletion { location, .. } => { /* ... */ }
            Modification { location, .. } => { /* ... */ }
            Rewrite { location, .. } => { /* ... */ }
        }
        Ok(Action::Continue)
    })?;
```

Our implementation in `commit_touches_path()` uses this identical pattern ✅

---

## FILTER SEMANTICS

### Supported Behaviors

| User Input | Matches Commits Touching |
|------------|-------------------------|
| `src/log.rs` | Exact file `src/log.rs` |
| `src` or `src/` | Any file under `src/` directory (recursive) |
| `/absolute/path/to/src/lib.rs` | Converted to repo-relative, then exact match |

### Edge Cases (Already Handled)

1. **Root commits** (no parent): Check if path exists in tree
2. **Merge commits** (multiple parents): Match if different from ANY parent
3. **Bare repositories**: Error during normalization
4. **Paths outside repo**: Error during normalization
5. **Invalid paths with `..`**: Error during normalization

---

## FILTER INTERACTION WITH OTHER OPTIONS

All filters combine with AND logic:

```rust
let results = log(
    repo,
    LogOpts::new()
        .max_count(50)              // Stop after 50 matching commits
        .since(date)                // Only commits after date
        .until(date)                // Only commits before date  
        .path("src/log.rs")         // Only commits touching src/log.rs
);
// Returns: First 50 commits between dates that touched src/log.rs
```

**Filter Order** (affects performance):
1. Time filters (fast - just timestamp comparison)
2. Path filter (slower - requires tree diff) ← Add here
3. Count limit (applied after all filters)

---

## EXACT CODE CHANGES

### File: `src/log.rs`

**Change Location**: After line 146 (after time filters)

**Add these lines**:
```rust
// Apply path filter if specified
if let Some(ref filter_path) = normalized_path {
    match commit_touches_path(&repo, &commit, filter_path) {
        Ok(touches) => {
            if !touches {
                continue;  // Skip commits that don't touch the path
            }
        }
        Err(e) => {
            let _ = tx.send(Err(e));
            return;
        }
    }
}
```

**No other changes needed!** All supporting code exists.

---

## VERIFICATION APPROACH

### Manual Testing Commands

After implementation, test with real repository:

```bash
# Test exact file match
git log -- src/log.rs             # Git's output
# Compare with gitgix API call

# Test directory match  
git log -- src/                   # Git's output
# Compare with gitgix API call

# Test with count limit
git log -10 -- src/log.rs         # Git's output
# Compare with gitgix max_count(10).path("src/log.rs")

# Test with date range
git log --since="2024-01-01" -- src/log.rs
# Compare with gitgix since() + path()
```

### Expected Behavior

- Same commit IDs in same order as `git log -- <path>`
- Commit count matches git's output
- No commits that didn't touch the path
- Clear errors for invalid paths

---

## DEFINITION OF DONE

### Required Changes
- [x] Helper functions implemented (already done!)
- [x] Path normalization working (already done!)
- [ ] Path filter applied in iteration loop ← **ONLY REMAINING TASK**
- [ ] Code compiles without errors/warnings

### Functional Requirements  
- [ ] Exact file path filtering works
- [ ] Directory path filtering works (recursive)
- [ ] Absolute and relative paths work
- [ ] Filters combine correctly (AND logic)
- [ ] Clear errors for invalid paths
- [ ] Clear errors for bare repositories

### Not Required
- No unit tests
- No integration tests
- No benchmarks
- No extensive documentation changes
- No wildcard/glob support
- No rename following

---

## DEPENDENCIES & IMPORTS

All required imports already present in `src/log.rs`:
- ✅ `std::path::PathBuf` (line 7)
- ✅ `chrono::{DateTime, Utc}` (line 9)
- ✅ `tokio::sync::mpsc` (line 10)
- ✅ `gix` types (implicit via crate usage)
- ✅ `gix::bstr::ByteSlice` (used in commit_touches_path)
- ✅ `gix::objs::FindExt` (line 232)
- ✅ `gix::object::tree::diff::{Change, Action}` (line 274, 281)

**No new imports needed!**

---

## REFERENCES

### Internal Code
- [`src/log.rs:74`](../src/log.rs:74) - LogOpts struct with path field
- [`src/log.rs:79-87`](../src/log.rs:79-87) - Path normalization call (already done)
- [`src/log.rs:108-169`](../src/log.rs:108-169) - Main commit iteration loop
- [`src/log.rs:189-211`](../src/log.rs:189-211) - normalize_path() implementation
- [`src/log.rs:216-237`](../src/log.rs:216-237) - change_matches_path() implementation
- [`src/log.rs:239-296`](../src/log.rs:239-296) - commit_touches_path() implementation

### External References
- [`tmp/gitoxide/gitoxide-core/src/hours/core.rs:128-150`](../tmp/gitoxide/gitoxide-core/src/hours/core.rs) - Gitoxide tree diff example
- [`tmp/gitoxide/gitoxide-core/src/query/engine/update.rs:213-240`](../tmp/gitoxide/gitoxide-core/src/query/engine/update.rs) - Another tree diff example
- Gix documentation: https://docs.rs/gix/latest/gix/

---

## IMPLEMENTATION CHECKLIST

```
Phase 1: Code Change (15 minutes)
├─ [ ] Open src/log.rs in editor
├─ [ ] Navigate to line 146 (after time filters)
├─ [ ] Add path filter code block (13 lines)
├─ [ ] Save file
└─ [ ] Verify code compiles: cargo check

Phase 2: Verification (10 minutes)
├─ [ ] Test exact file match
├─ [ ] Test directory match
├─ [ ] Test with count limit
├─ [ ] Test with date filters
├─ [ ] Test error cases (invalid path, outside repo)
└─ [ ] Compare output with git log

Phase 3: Cleanup (5 minutes)
├─ [ ] Verify no warnings: cargo clippy
├─ [ ] Format code: cargo fmt
└─ [ ] Final build: cargo build
```

**Total Time**: ~30 minutes

---

## CORE INSIGHT

This is NOT a complex feature implementation. This is a **5-line integration** of existing, working code.

**Before**: Path normalized but not used  
**After**: Path filter applied using existing helper function

The hard work (tree diffing, path matching, edge cases) is already done correctly. We just need to call it.

---

## SUCCESS CRITERIA

**Task is complete when:**
1. ✅ Code at line 146 applies path filter using `commit_touches_path()`
2. ✅ Commits filtered to only those touching specified path
3. ✅ `cargo check` passes with no errors
4. ✅ Manual testing matches `git log -- <path>` behavior

**Task is NOT complete if:**
- ❌ Path filter code still not in main loop
- ❌ Commits not filtered by path
- ❌ Code doesn't compile
