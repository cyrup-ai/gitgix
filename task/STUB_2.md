# STUB_2: Implement Merge Ancestor Detection

## OBJECTIVE

Implement proper commit ancestry detection in `src/merge.rs` using graph traversal. Currently, the `is_ancestor` function only checks if two commits are identical, which breaks merge base calculations and fast-forward merge detection.

## PRIORITY

**CRITICAL** - Merge operations depend on accurate ancestry detection

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/merge.rs` modifications

## CURRENT STATE

**File:** `src/merge.rs:133`

```rust
fn is_ancestor(_repo: &RepoHandle, ancestor: CommitId, descendant: CommitId) -> GitResult<bool> {
    // Simplified implementation - in practice, this would use a proper graph traversal
    // For now, just check if they're the same commit
    Ok(ancestor == descendant)
}
```

The function currently:
- Only returns true if commits are identical
- Does NOT traverse the commit graph
- Does NOT check if ancestor is reachable from descendant
- Breaks merge base and fast-forward detection

## SUBTASKS

### SUBTASK 1: Research gix Commit Graph Traversal

Investigate gix APIs for commit graph operations:
- How to access commit parents
- How to perform graph traversal (BFS or DFS)
- Efficient ancestor checking algorithms
- gix's built-in ancestry checking (if available)

**Research locations:**
- gix documentation: https://docs.rs/gix/latest/gix/
- gix::traverse or gix::revision modules
- Look for `is_ancestor`, `merge_base`, or graph traversal APIs

### SUBTASK 2: Implement Graph Traversal Algorithm

Choose and implement an efficient algorithm:

**Option A: Use gix built-in (preferred)**
- Check if gix provides `is_ancestor` or similar
- Use native implementation if available

**Option B: BFS traversal (if no built-in)**
- Start from descendant commit
- Traverse parents breadth-first
- Check if ancestor is encountered
- Stop early when found or graph exhausted

**Option C: Paint-based algorithm**
- Use commit generation numbers if available
- More efficient for large graphs

### SUBTASK 3: Handle Edge Cases

Implement proper handling for:
- Same commit (ancestor == descendant) → true
- Direct parent relationship → true
- Multiple generation gaps → check full path
- Unreachable commits → false
- Disconnected history → false
- Invalid commit IDs → return error

### SUBTASK 4: Use RepoHandle Properly

Update function to use the `_repo` parameter:
- Remove underscore prefix from `_repo`
- Extract gix repository reference
- Access commit graph through proper APIs

**Location:** `src/merge.rs:131-135`

### SUBTASK 5: Optimize for Common Cases

Add fast-path checks:
1. If commits are equal, return true immediately
2. Check generation numbers if available (newer commits can't be ancestors)
3. Use bloom filters or other optimizations if gix provides them

### SUBTASK 6: Remove Stub Comments

Clean up:
- Remove "Simplified implementation" comment
- Remove "For now" comment at line 133
- Add clear documentation explaining the ancestry check

## DEFINITION OF DONE

- [ ] Proper commit graph traversal implemented
- [ ] Correctly identifies when ancestor is reachable from descendant
- [ ] Handles all edge cases (same commit, unreachable, etc.)
- [ ] RepoHandle parameter is used (no underscore prefix)
- [ ] All stub comments removed
- [ ] Code compiles without errors
- [ ] NO test code written
- [ ] NO benchmark code written

## RESEARCH NOTES

### Git Ancestry Semantics:
- Commit A is an ancestor of B if there's a path from B to A following parent links
- Every commit is its own ancestor
- Merge commits have multiple parents (must check all paths)

### Algorithm Complexity:
- BFS: O(n) where n is commits between descendant and ancestor
- With generation numbers: can skip if generation(ancestor) > generation(descendant)
- Bloom filters can provide fast negative answers

### Key gix APIs to investigate:
- `gix::Repository::find_commit()` or similar
- `gix::Commit::parent_ids()` or `parents()`
- `gix::traverse::commit::Ancestors` or similar iterator
- Check for built-in `is_ancestor` in revision or traverse modules

## IMPLEMENTATION STRATEGY

1. Start by checking gix docs for built-in ancestor detection
2. If built-in exists, use it directly
3. If not, implement BFS traversal
4. Add early exit optimizations
5. Test manually with known ancestor relationships in the repo

## RELATED FILES

- `src/merge.rs` (primary modification target)
- Look for existing commit traversal examples in the codebase
- Check `src/log.rs` for commit iteration patterns

## USAGE CONTEXT

The `is_ancestor` function is used in:
- `find_merge_base` to determine common ancestors
- Fast-forward merge detection
- Branch relationship checking

Incorrect ancestry detection causes:
- Incorrect merge base calculation
- Failed fast-forward merges
- Potential data loss in merge operations
