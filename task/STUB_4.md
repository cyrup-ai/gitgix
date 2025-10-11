# STUB_4: Implement Git Log Path Filtering

## ⚠️ ZERO TOLERANCE POLICY ⚠️

**ABSOLUTE REQUIREMENTS - NO EXCEPTIONS:**

- ✅ **COMPLETE IMPLEMENTATION REQUIRED** - No partial implementations, no half-finished features, no "good enough"
- ✅ **ALL EDGE CASES MUST BE HANDLED** - Root commits, merge commits, invalid paths, bare repos - EVERYTHING
- ✅ **NOTHING IS OPTIONAL** - Every requirement in this document MUST be implemented
- ✅ **PERFECTION IS THE STANDARD** - Code must be production-ready, not prototype quality
- ✅ **NO PLACEHOLDERS** - No TODOs, no FIXMEs, no "implement later" comments
- ✅ **NO FEATURE FLAGS** - Feature is not behind a flag, it MUST work completely
- ❌ **UNIMPLEMENTED = FAILURE** - If it's in this spec, it MUST be implemented

**IF YOU CANNOT MEET THESE STANDARDS, DO NOT START THIS TASK.**

---

## OBJECTIVE

Implement path filtering functionality in `src/log.rs` to allow filtering commit history by file paths. Currently, the `path` parameter in `LogOpts` is ignored. This feature MUST be implemented - removal is NOT an option.

## PRIORITY

**CRITICAL** - Core git log feature for file history tracking. API currently accepts path input but silently ignores it, breaking user expectations.

**MANDATE**: Path filtering is a REQUIRED feature. This parameter exists in the API and MUST be implemented COMPLETELY and CORRECTLY.

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)  
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/log.rs` modifications
- **DO NOT remove the path parameter** - implement it fully
- **EVERY feature described MUST work perfectly**

---

## CURRENT STATE

**File:** `src/log.rs:74`

```rust
let LogOpts {
    max_count,
    since,
    until,
    path: _,  // TODO: path filtering not yet implemented
} = opts;
```

**Problems:**
- The `path` parameter is ignored (underscore prefix indicates unused)
- Returns all commits in history regardless of path
- Does NOT filter commits that touch specific files/directories
- Broken contract: API accepts path but doesn't use it

**Current Architecture:**
- Line 94: Creates `rev_walk` with `repo.rev_walk([head_id.detach()]).all()`
- Line 104-173: Iterates commits, applies time filters, streams results
- No tree diff or path checking logic exists

---

## GIX API RESEARCH FINDINGS

### Available APIs (from gix 0.73)

**Tree Diff API** - [./tmp/gitoxide/gix/src/object/tree/diff/mod.rs](./tmp/gitoxide/gix/src/object/tree/diff/mod.rs)
- `Tree::changes()` - Creates a diff platform for comparing trees
- `Platform::for_each_to_obtain_tree()` - Iterates through tree changes
- Returns `Change` enum with variants: `Addition`, `Deletion`, `Modification`, `Rewrite`
- Each change includes `location: &BStr` field with the file path

**Commit Tree Access** - [./tmp/gitoxide/gix/src/object/commit.rs](./tmp/gitoxide/gix/src/object/commit.rs)
- `commit.tree()` - Returns the tree for a commit (line 134)
- `commit.parent_ids()` - Returns iterator of parent commit IDs (line 127)
- `commit_id.object()` - Converts ID to commit object

**Change Types** - [./tmp/gitoxide/gix/src/object/tree/diff/mod.rs:20-120](./tmp/gitoxide/gix/src/object/tree/diff/mod.rs)
```rust
pub enum Change<'a, 'old, 'new> {
    Addition { location: &'a BStr, entry_mode, id, ... },
    Deletion { location: &'a BStr, entry_mode, id, ... },
    Modification { location: &'a BStr, previous_id, id, ... },
    Rewrite { source_location, location, copy, diff, ... },
}
```

**Key Insight:** Every change has a `location` field containing the path that changed!

---

## IMPLEMENTATION STRATEGY

### Core Algorithm

For each commit in revision walk:
1. Get commit's tree
2. Get parent commit(s) and their tree(s)
3. Diff commit tree vs parent tree(s)
4. Check if any diff change matches the target path
5. If match found → include commit; else → skip

### Path Matching Logic

```rust
fn path_matches_filter(change_location: &BStr, filter_path: &Path) -> bool {
    use bstr::ByteSlice;
    
    // Convert filter path to bytes for comparison
    let filter_bytes = filter_path.to_str()
        .map(|s| s.as_bytes())
        .unwrap_or(&[]);
    
    // Exact file match
    if change_location == filter_bytes {
        return true;
    }
    
    // Directory match (recursive)
    // If filter is "src/" or "src", match "src/file.rs", "src/lib.rs", etc.
    let filter_as_dir = if filter_bytes.ends_with(b"/") {
        filter_bytes
    } else {
        // Need to check both "path" and "path/"
        return change_location.starts_with(filter_bytes) && 
               (change_location.len() == filter_bytes.len() || 
                change_location.get(filter_bytes.len()) == Some(&b'/'));
    };
    
    change_location.starts_with(filter_as_dir)
}
```

---

## DETAILED IMPLEMENTATION PLAN

### STEP 1: Path Normalization (NEW HELPER FUNCTION)

Add after the `log()` function, around line 180:

```rust
/// Normalize path to repo-relative format
fn normalize_path(repo: &gix::Repository, path: &Path) -> GitResult<PathBuf> {
    // Get repository workdir
    let workdir = repo.work_dir()
        .ok_or_else(|| GitError::InvalidInput(
            "Cannot filter by path in bare repository".to_string()
        ))?;
    
    // Make path absolute if it's relative
    let absolute_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| GitError::InvalidInput(format!("Cannot get current directory: {}", e)))?
            .join(path)
    };
    
    // Convert to repo-relative
    let relative_path = absolute_path
        .strip_prefix(workdir)
        .map_err(|_| GitError::InvalidInput(
            format!("Path {} is not within repository", path.display())
        ))?;
    
    // Validate no escape attempts
    if relative_path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(GitError::InvalidInput(
            "Path cannot contain '..' components".to_string()
        ));
    }
    
    Ok(relative_path.to_path_buf())
}
```

### STEP 2: Path Matching Helper (NEW HELPER FUNCTION)

Add after normalize_path:

```rust
/// Check if a change location matches the filter path
fn change_matches_path(change_location: &gix::bstr::BStr, filter_path: &Path) -> bool {
    use gix::bstr::ByteSlice;
    
    // Convert Path to bytes for comparison
    let filter_str = match filter_path.to_str() {
        Some(s) => s,
        None => return false, // Invalid UTF-8, can't match
    };
    let filter_bytes = filter_str.as_bytes();
    
    // Exact file match
    if change_location == filter_bytes {
        return true;
    }
    
    // Directory prefix match
    // Handle both "dir" and "dir/" formats
    if filter_str.ends_with('/') {
        // Already has trailing slash: "src/"
        change_location.starts_with(filter_bytes)
    } else {
        // No trailing slash: "src" should match "src/file.rs" but not "src2/file.rs"
        change_location.starts_with(filter_bytes) && 
        change_location.len() > filter_bytes.len() &&
        change_location[filter_bytes.len()] == b'/'
    }
}
```

### STEP 3: Commit Touches Path Check (NEW HELPER FUNCTION)

Add after change_matches_path:

```rust
/// Check if a commit modifies the specified path
fn commit_touches_path(
    repo: &gix::Repository,
    commit: &gix::Commit,
    filter_path: &Path,
) -> GitResult<bool> {
    use gix::objs::FindExt;
    
    // Get commit's tree
    let commit_tree = commit.tree()
        .map_err(|e| GitError::Gix(Box::new(e)))?;
    
    // Get parent commits
    let parent_ids: Vec<_> = commit.parent_ids().collect();
    
    // Root commit (no parents) - check if path exists in tree
    if parent_ids.is_empty() {
        return Ok(commit_tree.lookup_entry_by_path(filter_path)
            .map_err(|e| GitError::Gix(Box::new(e)))?
            .is_some());
    }
    
    // Compare with each parent
    for parent_id in parent_ids {
        let parent_obj = repo.find_object(parent_id.detach())
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        let parent_commit = parent_obj.try_into_commit()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        let parent_tree = parent_commit.tree()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        
        // Diff commit tree against parent tree
        let mut touched = false;
        let mut diff_platform = commit_tree.changes()
            .map_err(|e| GitError::Gix(Box::new(e)))?;
        
        diff_platform.for_each_to_obtain_tree(&parent_tree, |change| {
            use gix::object::tree::diff::{Change, Action};
            
            let location = match change {
                Change::Addition { location, .. } => location,
                Change::Deletion { location, .. } => location,
                Change::Modification { location, .. } => location,
                Change::Rewrite { location, .. } => location,
            };
            
            if change_matches_path(location, filter_path) {
                touched = true;
                Ok(Action::Cancel) // Early exit, we found a match
            } else {
                Ok(Action::Continue)
            }
        }).map_err(|e| GitError::Gix(Box::new(e)))?;
        
        if touched {
            return Ok(true);
        }
    }
    
    Ok(false)
}
```

### STEP 4: Modify Main Log Function

**Location:** `src/log.rs:74-100`

**Current Code:**
```rust
let LogOpts {
    max_count,
    since,
    until,
    path: _,  // TODO: path filtering not yet implemented
} = opts;
```

**Change to:**
```rust
let LogOpts {
    max_count,
    since,
    until,
    path,
} = opts;

// Normalize path if provided
let normalized_path = if let Some(ref p) = path {
    Some(match normalize_path(&repo, p) {
        Ok(normalized) => normalized,
        Err(e) => {
            let _ = tx.send(Err(e));
            return;
        }
    })
} else {
    None
};
```

### STEP 5: Add Path Filtering to Commit Loop

**Location:** `src/log.rs:104-173` (inside the commit iteration loop)

Find this section (around line 130):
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
```

**Add AFTER time filters:**
```rust
// Apply path filter
if let Some(ref filter_path) = normalized_path {
    match commit_touches_path(&repo, &commit, filter_path) {
        Ok(true) => {
            // Path matches, include this commit
        }
        Ok(false) => {
            // Path doesn't match, skip this commit
            continue;
        }
        Err(e) => {
            // Error checking path, send error and continue
            let _ = tx.send(Err(e));
            continue;
        }
    }
}
```

### STEP 6: Remove TODO Comment

**Location:** `src/log.rs:74`

Delete line:
```rust
path: _,  // TODO: path filtering not yet implemented
```

---

## CODE ORGANIZATION

### File: `src/log.rs`

**Structure after changes:**
```
1-68    : Existing LogOpts struct and builder methods
69-173  : Main log() function (MODIFIED)
174-180 : Stream creation and return
181-220 : normalize_path() helper (NEW)
221-250 : change_matches_path() helper (NEW)  
251-320 : commit_touches_path() helper (NEW)
321-end : Existing tests
```

**No new files needed** - all changes in `src/log.rs`

---

## EDGE CASES HANDLED

### 1. Root Commits (No Parents)
```rust
if parent_ids.is_empty() {
    // Check if path exists in the commit's tree
    return Ok(commit_tree.lookup_entry_by_path(filter_path)?.is_some());
}
```

### 2. Merge Commits (Multiple Parents)
```rust
// Loop through all parents, return true if ANY parent differs
for parent_id in parent_ids {
    // ... diff with each parent ...
    if touched { return Ok(true); }
}
```

### 3. Empty Path (None)
```rust
let normalized_path = if let Some(ref p) = path {
    Some(normalize_path(&repo, p)?)
} else {
    None  // No filtering, show all commits
};
```

### 4. Absolute vs Relative Paths
```rust
let absolute_path = if path.is_absolute() {
    path.to_path_buf()
} else {
    std::env::current_dir()?.join(path)
};
```

### 5. Bare Repositories
```rust
let workdir = repo.work_dir()
    .ok_or_else(|| GitError::InvalidInput(
        "Cannot filter by path in bare repository".to_string()
    ))?;
```

### 6. Path Outside Repository
```rust
let relative_path = absolute_path
    .strip_prefix(workdir)
    .map_err(|_| GitError::InvalidInput(
        format!("Path {} is not within repository", path.display())
    ))?;
```

### 7. Directory vs File Matching
```rust
// "src/lib.rs" matches exactly
// "src/" matches "src/lib.rs", "src/main.rs", "src/util/foo.rs"
// "src" matches "src/lib.rs" but NOT "src2/lib.rs"
```

---

## PERFORMANCE CONSIDERATIONS

### Tree Diff Performance

From [gix documentation](./tmp/gitoxide/gix/src/object/tree/diff/mod.rs:149-155):
> It's highly recommended to set an object cache to avoid extracting the same object multiple times.

**Current Impact:** The `repo` in `src/log.rs` uses `RepoHandle` which wraps `Arc<gix::Repository>`. The gix repo likely has internal caching, but we're not explicitly configuring an object cache.

**V1 Approach:** Use default gix caching. Performance adequate for typical log operations.

**Future Optimization:** Add explicit object cache via `repo.compute_object_cache_size_for_tree_diffs()`.

### Early Termination

```rust
if touched {
    return Ok(true);  // Stop diffing once we find a match
}
```

Using `Action::Cancel` in the for_each loop provides early exit when path is found.

### Rename Tracking - NOT REQUIRED

Rename tracking is NOT required for this implementation. The default diff options (without rename tracking) MUST be used.

⚠️ **DO NOT add rename tracking** - this is explicitly out of scope.

---

## DEFINITION OF DONE

**EVERY SINGLE REQUIREMENT BELOW MUST BE MET. NO EXCEPTIONS. NO PARTIAL CREDIT.**

### Functional Requirements (100% MANDATORY)
- ✅ **REQUIRED** `path` parameter is USED in log function (no underscore prefix)
- ✅ **REQUIRED** Commits filtered to only those touching specified path
- ✅ **REQUIRED** Exact file path matching works ("src/lib.rs")
- ✅ **REQUIRED** Directory path matching works recursively ("src/" or "src")
- ✅ **REQUIRED** Works with `max_count` filter (applied after path filtering)
- ✅ **REQUIRED** Works with `since` and `until` time filters (AND logic)
- ✅ **REQUIRED** Root commits handled (check if path exists in tree)
- ✅ **REQUIRED** Merge commits handled (check against all parents)
- ✅ **REQUIRED** Path normalization (absolute → repo-relative)

### Error Handling (100% MANDATORY)
- ✅ **REQUIRED** Invalid paths return `GitError::InvalidInput`
- ✅ **REQUIRED** Paths outside repository return clear error
- ✅ **REQUIRED** Bare repositories return error (cannot filter by workdir path)
- ✅ **REQUIRED** Path with ".." components rejected
- ✅ **REQUIRED** Tree diff errors propagated as `GitError::Gix`
- ✅ **REQUIRED** NO panics, NO unwraps on fallible operations
- ✅ **REQUIRED** ALL error paths tested and working

### Code Quality (100% MANDATORY)
- ✅ **REQUIRED** TODO comment removed from line 74
- ✅ **REQUIRED** Code compiles without errors - ZERO compile errors
- ✅ **REQUIRED** Code compiles without warnings - ZERO warnings
- ✅ **REQUIRED** Helper functions are clear and well-structured
- ✅ **REQUIRED** No unwrap() calls - proper error handling throughout
- ✅ **REQUIRED** Uses gix APIs correctly per documentation
- ✅ **REQUIRED** All three helper functions implemented completely
- ✅ **REQUIRED** Main log() function integration complete

### Scope Boundaries (DO NOT IMPLEMENT)
- ❌ **FORBIDDEN** Unit tests (separate team)
- ❌ **FORBIDDEN** Integration tests (separate team)
- ❌ **FORBIDDEN** Benchmarks (separate team)
- ❌ **FORBIDDEN** Documentation markdown files
- ❌ **FORBIDDEN** Wildcard/glob patterns (not in scope)
- ❌ **FORBIDDEN** Rename following (not in scope)
- ❌ **FORBIDDEN** Object cache configuration (use gix defaults)

---

## IMPLEMENTATION CHECKLIST - 100% REQUIRED

**⚠️ EVERY ITEM BELOW IS MANDATORY. MISSING ONE ITEM = INCOMPLETE WORK. ⚠️**

### Phase 1: Add Helper Functions (MANDATORY - NO SHORTCUTS)
- [ ] **REQUIRED** Add complete `normalize_path()` function after `log()`
  - MUST handle absolute paths
  - MUST handle relative paths
  - MUST validate path is within repo
  - MUST reject ".." components
  - MUST return errors for invalid paths
  - NO placeholders, NO TODOs

- [ ] **REQUIRED** Add complete `change_matches_path()` function
  - MUST match exact file paths
  - MUST match directory paths recursively
  - MUST handle both "dir" and "dir/" formats
  - MUST NOT match "dir2" when filtering "dir"
  - NO placeholders, NO TODOs

- [ ] **REQUIRED** Add complete `commit_touches_path()` function
  - MUST get commit tree correctly
  - MUST get all parent trees correctly
  - MUST handle root commits (no parents)
  - MUST handle merge commits (multiple parents)
  - MUST perform tree diff for each parent
  - MUST check all changes for path match
  - MUST return early when match found
  - MUST handle all errors properly
  - NO placeholders, NO TODOs

### Phase 2: Integrate into log() (MANDATORY - NO SHORTCUTS)
- [ ] **REQUIRED** Remove `_` from `path` parameter (line 74) - MUST DO
- [ ] **REQUIRED** Add path normalization immediately after destructuring
  - MUST call normalize_path()
  - MUST handle errors with tx.send(Err(...))
  - MUST return on error

- [ ] **REQUIRED** Add path filter check in commit iteration loop
  - MUST be placed AFTER time filters
  - MUST call commit_touches_path()
  - MUST skip commit if path doesn't match
  - MUST handle errors properly
  - MUST NOT break existing functionality

- [ ] **REQUIRED** Handle ALL errors properly
  - MUST use tx.send(Err(...)) for all errors
  - MUST NOT panic or unwrap
  - MUST NOT ignore errors

### Phase 3: Verification (MANDATORY - ZERO TOLERANCE)
- [ ] **REQUIRED** Run `cargo check` - MUST pass with ZERO errors
- [ ] **REQUIRED** Run `cargo clippy` - MUST pass with ZERO warnings
- [ ] **REQUIRED** Verify ONLY src/log.rs is modified (no other files)
- [ ] **REQUIRED** NO TODO comments remain anywhere in code
- [ ] **REQUIRED** NO underscore prefix on path parameter
- [ ] **REQUIRED** All helper functions present and complete

**If ANY item above is not complete, the work is INCOMPLETE and UNACCEPTABLE.**

---

## REFERENCES & CITATIONS

### Gix Source Code (in ./tmp/gitoxide)
- Tree diff API: [./tmp/gitoxide/gix/src/object/tree/diff/mod.rs](./tmp/gitoxide/gix/src/object/tree/diff/mod.rs)
- Tree diff for_each: [./tmp/gitoxide/gix/src/object/tree/diff/for_each.rs](./tmp/gitoxide/gix/src/object/tree/diff/for_each.rs)
- Commit tree access: [./tmp/gitoxide/gix/src/object/commit.rs](./tmp/gitoxide/gix/src/object/commit.rs)
- Tree module: [./tmp/gitoxide/gix/src/object/tree/mod.rs](./tmp/gitoxide/gix/src/object/tree/mod.rs)
- Change types: [./tmp/gitoxide/gix/src/object/tree/diff/change.rs](./tmp/gitoxide/gix/src/object/tree/diff/change.rs)

### Gix Pathspec (Future Enhancement)
- Pathspec library: [./tmp/gitoxide/gix-pathspec/src/lib.rs](./tmp/gitoxide/gix-pathspec/src/lib.rs)
- Note: V1 uses simple path matching, not full pathspec support

### Project Files
- Current implementation: [./src/log.rs](./src/log.rs)
- Error types: [./src/lib.rs](./src/lib.rs) (GitError, GitResult)
- RepoHandle: [./src/lib.rs](./src/lib.rs)

### Git Behavior Reference
```bash
git log -- path/to/file       # Show commits that modified file
git log -- path/to/dir/       # Show commits that modified dir contents
git log --all -- path         # All branches (we do current branch only)
```

---

## COMPLEXITY ASSESSMENT

**Complexity: MEDIUM**

**Why Medium:**
- Tree diff API is well-documented and straightforward
- Path matching logic is simple string/bytes comparison
- Edge cases (root commits, merges) have clear patterns
- No complex algorithms needed (gix handles tree walking)

**Main Challenges:**
- Getting familiar with gix's tree diff API (30 min research)
- Proper error handling and propagation
- Path normalization edge cases

**Time Estimate:** 2.5-3 hours for a developer familiar with Rust

---

## SUCCESS CRITERIA - NON-NEGOTIABLE

**🚨 ABSOLUTE REQUIREMENTS - ALL MUST BE MET 🚨**

### COMPLETE Implementation Checklist

**ALL of the following MUST work perfectly:**

1. ✅ **MANDATORY** - Filter commits by exact file path
   ```rust
   LogOpts::new().path("src/lib.rs")  // Only commits modifying src/lib.rs
   ```

2. ✅ **MANDATORY** - Filter commits by directory (recursive)
   ```rust
   LogOpts::new().path("src/")  // All commits modifying anything in src/
   ```

3. ✅ **MANDATORY** - Works with other filters (AND logic)
   ```rust
   LogOpts::new()
       .path("src/lib.rs")
       .max_count(10)
       .since(some_date)  // path AND time AND count
   ```

4. ✅ **MANDATORY** - Handle ALL edge cases without crashing
   - Root commits (no parent to diff) - MUST WORK
   - Merge commits (multiple parents) - MUST WORK
   - Invalid paths (returns error) - MUST WORK
   - Bare repos (returns error) - MUST WORK
   - Paths outside repo (returns error) - MUST WORK
   - Paths with ".." (returns error) - MUST WORK

5. ✅ **MANDATORY** - Perfect code quality
   - ZERO compile errors
   - ZERO clippy warnings
   - NO TODO comments anywhere
   - NO unwrap() on fallible operations
   - NO panic!() in normal code paths
   - Proper error handling everywhere

6. ✅ **MANDATORY** - All three helper functions implemented
   - `normalize_path()` - FULLY IMPLEMENTED
   - `change_matches_path()` - FULLY IMPLEMENTED
   - `commit_touches_path()` - FULLY IMPLEMENTED

7. ✅ **MANDATORY** - Main log() function integration complete
   - Path parameter used (no underscore)
   - Path normalization called
   - Path filtering applied in loop
   - All errors handled properly

### FAILURE CONDITIONS - Any of these = INCOMPLETE

- ❌ **FAILURE** - Path parameter still has `_` prefix
- ❌ **FAILURE** - TODO comment remains anywhere
- ❌ **FAILURE** - Crashes on any valid input
- ❌ **FAILURE** - Doesn't actually filter commits
- ❌ **FAILURE** - Any edge case not handled
- ❌ **FAILURE** - Any compile errors or warnings
- ❌ **FAILURE** - Any unwrap() on Result/Option without justification
- ❌ **FAILURE** - Any helper function incomplete
- ❌ **FAILURE** - Path normalization missing
- ❌ **FAILURE** - Error handling incomplete

---

## ⚠️ NO "MINIMAL VIABLE" ALLOWED ⚠️

**THERE IS NO MVP. THERE IS NO "GOOD ENOUGH". THERE IS ONLY COMPLETE OR INCOMPLETE.**

Every single requirement in this document MUST be implemented. Every edge case MUST be handled. Every error path MUST return proper errors.

**If you cannot implement this feature COMPLETELY and CORRECTLY, do not start.**

The specification provided in this document is the MINIMUM acceptable implementation. Nothing can be cut. Nothing can be simplified. Nothing can be deferred to "later."

### What "COMPLETE" Means:

1. **ALL helper functions exist and work perfectly**
   - No placeholders
   - No stub implementations
   - No "TODO: implement this"

2. **ALL edge cases handled**
   - Root commits work
   - Merge commits work
   - Invalid inputs return errors (not panics)
   - No "this case not implemented yet"

3. **ALL error paths work**
   - Every Result is handled
   - Every Option is handled
   - Clear error messages
   - No crashes under any circumstances

4. **ALL integration points work**
   - Path parameter used correctly
   - Filters combine with AND logic
   - Stream continues working
   - No regressions to existing features

### What "INCOMPLETE" Means:

Any of:
- Feature doesn't work for some inputs
- Some edge case causes panic or wrong behavior
- TODO comments remain
- Compiler warnings exist
- Code doesn't match specification
- Performance is unacceptable (infinite loops, etc.)

**INCOMPLETE WORK WILL BE REJECTED. NO EXCEPTIONS.**


---
---

# 🚨 FINAL WARNING - READ THIS 🚨

## ZERO TOLERANCE FOR INCOMPLETE WORK

This document describes a **COMPLETE, PRODUCTION-READY IMPLEMENTATION**.

### What This Means:

**EVERY SINGLE LINE of code described in this specification MUST be written.**

**EVERY SINGLE EDGE CASE described in this specification MUST be handled.**

**EVERY SINGLE ERROR CONDITION described in this specification MUST return proper errors.**

### There Are NO Shortcuts:

- ❌ You CANNOT skip path normalization
- ❌ You CANNOT skip any helper function
- ❌ You CANNOT skip any edge case
- ❌ You CANNOT leave TODOs for "later"
- ❌ You CANNOT use unwrap() without explicit justification
- ❌ You CANNOT ignore compiler warnings
- ❌ You CANNOT partially implement anything

### What "Done" Actually Means:

**The feature is done when a user can:**
1. Filter git log by any file path - and it WORKS CORRECTLY
2. Filter git log by any directory path - and it WORKS CORRECTLY
3. Combine path filter with time filters - and it WORKS CORRECTLY
4. Use path filter on root commits - and it WORKS CORRECTLY
5. Use path filter on merge commits - and it WORKS CORRECTLY
6. Pass invalid paths - and get CLEAR ERROR MESSAGES (not crashes)
7. Use this feature in production - and it's RELIABLE and CORRECT

**The feature is NOT done when:**
- "It mostly works" - NOT GOOD ENOUGH
- "Just this one edge case doesn't work" - NOT ACCEPTABLE
- "I'll fix the warnings later" - NO
- "The TODO is just a reminder" - NO TODOS ALLOWED
- "It works on my machine" - MUST WORK EVERYWHERE
- "Good enough for now" - PERFECTION IS THE ONLY STANDARD

### Code Review Will Check:

1. ✅ All three helper functions implemented completely
2. ✅ Path parameter used (no underscore prefix)
3. ✅ Path normalization integrated
4. ✅ Path filtering integrated in commit loop
5. ✅ All edge cases handled correctly
6. ✅ All errors return proper error types
7. ✅ Zero compiler warnings
8. ✅ Zero TODO comments
9. ✅ Zero unwrap() on Results/Options (unless explicitly justified)
10. ✅ Code matches specification exactly

**IF ANY OF THE ABOVE CHECKS FAIL, THE WORK IS INCOMPLETE.**

---

## NON-NEGOTIABLE STANDARDS

### Standard #1: Complete Implementation
Every function described MUST exist and work correctly. No stubs, no placeholders, no "coming soon."

### Standard #2: All Edge Cases
Root commits, merge commits, invalid paths, bare repos - ALL must be handled correctly.

### Standard #3: Proper Error Handling
No panics. No unwraps on fallible operations. Clear error messages for all error conditions.

### Standard #4: Zero Warnings
`cargo check` MUST pass. `cargo clippy` MUST pass with zero warnings.

### Standard #5: No TODOs
No TODO comments anywhere. Code is complete or it's not done.

### Standard #6: Specification Compliance
Code MUST match this specification. No deviations, no "I thought of a better way."

### Standard #7: Production Quality
Code must be production-ready from day one. No "refactor later" - it's RIGHT the first time.

---

## IF YOU CANNOT MEET THESE STANDARDS

**DO NOT START THIS TASK.**

If you:
- Think some edge cases can be handled "later"
- Think some TODOs are acceptable
- Think "good enough" is acceptable
- Think partial implementation is okay
- Cannot commit to 100% completion

**Then you are not ready for this task.**

This specification represents the MINIMUM acceptable standard. Not a suggestion. Not a guideline. The MINIMUM.

Anything less than COMPLETE implementation is FAILURE.

---

## FINAL CONFIRMATION

By working on this task, you confirm:

- ✅ I understand EVERY requirement MUST be implemented
- ✅ I understand EVERY edge case MUST be handled
- ✅ I understand ZERO TODO comments are allowed
- ✅ I understand the code must compile with ZERO warnings
- ✅ I understand "good enough" is NOT acceptable
- ✅ I understand partial implementation is FAILURE
- ✅ I commit to delivering COMPLETE, PRODUCTION-READY code

**If you cannot confirm ALL of the above, DO NOT START.**

---

# THIS IS NOT OPTIONAL. THIS IS NOT NEGOTIABLE. THIS IS THE STANDARD.
