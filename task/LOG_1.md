# LOG_1: Fix or Remove Broken Path Filtering in Log Operation

**OBJECTIVE**: Either implement path filtering functionality or remove the path parameter from LogOpts API to fix broken contract.

**PRIORITY**: HIGH - API silently ignores user input, causing confusion.

---

## DECISION POINT: Implement or Remove?

**Option A**: Implement path filtering (RECOMMENDED)
**Option B**: Remove path parameter entirely

Choose based on gix API capabilities. If gix supports path filtering easily, implement it. Otherwise, remove to prevent confusion.

---

## OPTION A: IMPLEMENT PATH FILTERING

### SUBTASK A1: Remove TODO Comment

**Location**: `src/log.rs:74`

**Current Code**:
```rust
path: _,  // TODO: path filtering not yet implemented
```

**What Needs to Change**:
```rust
path,  // Path filtering to be applied to walker
```

**Why**: We're implementing it, so TODO is obsolete.

---

### SUBTASK A2: Apply Path Filter to Rev Walk

**Location**: After line 100 (after creating rev_walk)

**What Needs to Change**:
Add path filtering if path option is provided.

**Implementation**:
```rust
// Apply path filter if specified
let mut rev_walk = if let Some(path_filter) = path {
    // Convert PathBuf to gix path format
    use gix::bstr::ByteSlice;
    let path_bytes = path_filter.as_os_str().as_encoded_bytes();

    gix_repo
        .rev_walk([head_id.detach()])
        .all()
        .map_err(|e| GitError::Gix(e.into()))?
        .filter_by_path(path_bytes.as_bstr())
} else {
    gix_repo
        .rev_walk([head_id.detach()])
        .all()
        .map_err(|e| GitError::Gix(e.into()))?
};
```

**Research Required**: Verify gix API method for path filtering (may be `.filter_by_path()`, `.with_path()`, or similar).

---

### SUBTASK A3: Verify Path Filtering Works

**Location**: Throughout the function

**What Needs to Change**:
Ensure filtered commits are correctly processed.

**Why**: Path filtering should only return commits that modified the specified path.

---

## OPTION B: REMOVE PATH PARAMETER

### SUBTASK B1: Remove Path from LogOpts Struct

**Location**: Multiple files

**Files to Change**:
1. `src/log.rs:20` - Remove `path: Option<PathBuf>` field
2. `src/log.rs:30` - Remove field from new()
3. `src/log.rs:52-56` - Remove path() builder method
4. `src/c.rs:245` - Remove `path: Option<PathBuf>` from trait definition

**Implementation**:
```rust
// In src/log.rs
pub struct LogOpts {
    pub max_count: Option<usize>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    // Remove: pub path: Option<PathBuf>,
}
```

---

### SUBTASK B2: Remove Path from Function

**Location**: `src/log.rs:70-75`

**What Needs to Change**:
```rust
let LogOpts {
    max_count,
    since,
    until,
    // Remove: path: _,
} = opts;
```

---

### SUBTASK B3: Update Tests

**Location**: `src/log.rs:200` (in tests)

**What Needs to Change**:
Remove `.path("src/main.rs")` from test assertions.

**Why**: API no longer supports path parameter.

---

### SUBTASK B4: Add Documentation Note

**Location**: Module docstring in `src/log.rs:1-4`

**What Needs to Change**:
Add note explaining limitation.

**Implementation**:
```rust
//! Git log operation with comprehensive options.
//!
//! This module provides the `LogOpts` builder pattern and log operation
//! implementation for the GitGix service.
//!
//! **Note**: Path filtering is not currently supported. To filter commits by path,
//! retrieve full log and filter results in application code.
```

---

## DEFINITION OF DONE

### If Option A (Implement):
- [ ] Path parameter is no longer ignored
- [ ] Commits filtered to only those affecting specified path
- [ ] All TODO comments removed
- [ ] Code compiles without warnings
- [ ] Filtered logs return correct subset of commits

### If Option B (Remove):
- [ ] Path parameter removed from LogOpts
- [ ] Path parameter removed from trait definition
- [ ] Tests updated to not use path
- [ ] Documentation explains limitation
- [ ] Code compiles without warnings

---

## RESEARCH NOTES

### gix Path Filtering API

Need to investigate:
- `RevWalk::filter_by_path()` or similar method
- How to convert `PathBuf` to gix path format
- Whether filtering is applied during walk or requires post-processing

### Path Filter Semantics

Git's path filtering shows commits where:
- File was added
- File was modified
- File was deleted
- File was renamed (with rename detection)

Simplified version may just check if path appears in commit diff.

### Alternative: Post-Processing

If gix doesn't support path filtering in walker, could implement as:
```rust
for commit in walker {
    // Get commit tree
    // Get parent tree
    // Check if path differs between trees
    // Only yield commit if path changed
}
```

This is more complex but possible if walker doesn't support filtering.

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Implement rename detection (separate feature)
- Change time filtering logic (already works)

**DO**:
- Choose Option A if gix supports it easily
- Choose Option B if implementation is complex
- Keep existing max_count, since, until filters working
- Document the decision clearly
