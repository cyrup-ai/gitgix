# STUB_4: Implement Git Log Path Filtering

## OBJECTIVE

Implement path filtering functionality in `src/log.rs` to allow filtering commit history by file paths. Currently, the `path` parameter in `LogOpts` is ignored.

## PRIORITY

**HIGH** - Core git log feature for file history tracking

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/log.rs` modifications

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

The function currently:
- Ignores the `path` parameter
- Returns all commits in history
- Does NOT filter commits that touch specific files/directories
- Underscore prefix indicates unused parameter

## SUBTASKS

### SUBTASK 1: Research gix Path Filtering

Investigate gix APIs for path-based commit filtering:
- How to filter commits by file path
- Tree diff operations to check if commit touches path
- Efficient pathspec matching
- Revision walking with path constraints

**Research locations:**
- gix documentation: https://docs.rs/gix/latest/gix/
- gix::traverse or gix::revision modules
- gix::diff for tree comparisons
- Look for `pathspec`, `diff_tree`, or filtering APIs

### SUBTASK 2: Understand Path Filter Semantics

Determine correct git log path behavior:
- Should match exact file path
- Should match directory (all files under it)
- Should follow renames (may be out of scope for v1)
- Pathspec patterns (wildcards, etc.)

Reference git log behavior:
```bash
git log -- path/to/file.rs        # commits touching this file
git log -- path/to/dir/            # commits touching files in dir
```

### SUBTASK 3: Implement Commit Filtering Logic

Add path filtering to revision walk:

**Option A: Use gix built-in filtering (preferred)**
- Check if `rev_walk` supports path constraints
- Pass pathspec to revision walker

**Option B: Manual filtering with tree diffs**
- For each commit, compare its tree with parent tree(s)
- Check if any changes touch the specified path
- Only include commits with matching changes

**Location:** Around line 94 in `src/log.rs`

### SUBTASK 4: Handle Multiple Path Scenarios

Support path filtering variations:
- Single file path
- Directory path (match all files under it)
- Root commits (no parent to diff against)
- Merge commits (multiple parents to check)
- Empty path (show all commits - current behavior)

### SUBTASK 5: Integrate with Existing Filters

Ensure path filtering works with:
- `max_count` limit
- `since` date filtering
- `until` date filtering
- All filters should be applied together (AND logic)

### SUBTASK 6: Handle Path Normalization

Normalize path input:
- Convert absolute paths to repo-relative
- Handle both forward and backward slashes
- Validate path is within repository
- Return error for invalid paths

### SUBTASK 7: Remove TODO and Update Code

Clean up:
- Remove underscore prefix from `path` parameter (line 74)
- Remove TODO comment
- Add documentation explaining path filter behavior
- Update function logic to use the path

## DEFINITION OF DONE

- [ ] Path parameter is used (no underscore prefix)
- [ ] Commits are filtered to only those touching the specified path
- [ ] Works with single files and directories
- [ ] Integrates with existing date and count filters
- [ ] Handles edge cases (root commits, merges, invalid paths)
- [ ] TODO comment removed
- [ ] Code compiles without errors
- [ ] NO test code written
- [ ] NO benchmark code written

## RESEARCH NOTES

### Git Log Path Filtering Behavior:
- `git log -- path` shows commits that modified path
- Compares each commit's tree with parent tree
- Path can be file or directory
- Follows directory recursively
- Empty path means no filtering (all commits)

### Performance Considerations:
- Tree diffs can be expensive for large histories
- May need to load and compare many trees
- gix may have optimized pathspec matching
- Consider caching tree objects

### Key gix APIs to investigate:
- `gix::revision::walk::Platform::with_pathspec()` or similar
- `gix::diff::tree::Changes` for tree comparisons
- `gix::pathspec::Pattern` for path matching
- `gix::Commit::tree()` and tree diff methods

## IMPLEMENTATION STRATEGY

1. Check if gix revision walker supports pathspec filtering
2. If yes, use built-in filtering (simplest)
3. If no, implement manual tree diff filtering
4. Start with exact file path matching
5. Extend to directory matching
6. Add path normalization and validation

## RELATED FILES

- `src/log.rs` (primary modification target)
- Check for tree diff examples in codebase
- May need to look at commit inspection patterns

## COMPLEXITY ASSESSMENT

This task is moderately complex but achievable in one session:
- If gix has pathspec support: ~2-3 hours
- If implementing manual tree diffs: ~4-6 hours

## MINIMUM VIABLE IMPLEMENTATION

For single-session completion, focus on:
1. Basic file path filtering (exact match)
2. Directory path filtering (recursive)
3. Integration with existing filters
4. Path normalization

Skip if time-constrained:
- Rename following
- Complex pathspec patterns (wildcards)
- Case-insensitive matching
- Negative patterns (excluding paths)

## ALTERNATIVE APPROACH: Split into Two Tasks?

If this proves too complex for one session, consider splitting:

**STUB_4A:** Basic file path filtering
- Exact file path matching only
- Simple tree diff implementation

**STUB_4B:** Advanced path filtering
- Directory filtering
- Pathspec patterns
- Optimization

However, try to complete in one session first. Only split if blocked.
