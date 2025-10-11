# MERGE_1: Implement Proper Ancestor Checking for Merge Operations

**OBJECTIVE**: Replace stub `is_ancestor()` function with proper commit graph traversal algorithm.

**PRIORITY**: HIGH - Current implementation always returns false, breaking merge logic.

---

## SUBTASK 1: Understand Current Broken Implementation

**Location**: `src/merge.rs:130-135`

**Current Code**:
```rust
fn is_ancestor(_repo: &RepoHandle, ancestor: CommitId, descendant: CommitId) -> GitResult<bool> {
    // Simplified implementation - in practice, this would use a proper graph traversal
    // For now, just check if they're the same commit
    Ok(ancestor == descendant)
}
```

**What Needs to Change**:
Replace entire function body with proper graph traversal.

**Why**: This stub always returns false unless commits are identical, breaking fast-forward detection and merge decisions.

---

## SUBTASK 2: Implement Graph Traversal Approach

**Location**: Replace function body from SUBTASK 1

**What Needs to Change**:
Use gix's revision walking to traverse commit graph.

**Implementation**:
```rust
fn is_ancestor(repo: &RepoHandle, ancestor: CommitId, descendant: CommitId) -> GitResult<bool> {
    // Quick check: if they're the same, ancestor relationship is trivially true
    if ancestor == descendant {
        return Ok(true);
    }

    let gix_repo = repo.raw()?;

    // Create revision walker starting from descendant
    let mut walker = gix_repo
        .rev_walk([descendant])
        .all()
        .map_err(|e| GitError::Gix(e.into()))?;

    // Walk the commit graph looking for ancestor
    for commit_result in walker {
        match commit_result {
            Ok(info) => {
                if info.id == ancestor {
                    return Ok(true);
                }
            }
            Err(e) => return Err(GitError::Gix(e.into())),
        }
    }

    // If we exhausted the graph without finding ancestor, it's not an ancestor
    Ok(false)
}
```

**Why**: This performs proper graph traversal following commit parent links.

---

## SUBTASK 3: Add Early Termination Optimization

**Location**: Within the walker loop from SUBTASK 2

**What Needs to Change**:
Add optimization to stop early if we've traversed too deep.

**Implementation** (optional enhancement):
```rust
let mut depth = 0;
const MAX_DEPTH: usize = 10000; // Prevent infinite loops on circular refs

for commit_result in walker {
    depth += 1;
    if depth > MAX_DEPTH {
        // If we've gone this deep, likely not an ancestor
        // Or graph is too complex
        return Ok(false);
    }

    match commit_result {
        Ok(info) => {
            if info.id == ancestor {
                return Ok(true);
            }
        }
        Err(e) => return Err(GitError::Gix(e.into())),
    }
}
```

**Why**: Prevents pathological cases on very large repositories or corrupted graphs.

---

## SUBTASK 4: Remove Misleading Comments

**Location**: Lines 131-133

**What Needs to Change**:
Delete comments about "simplified implementation" and "in practice".

**Why**: Code now uses proper implementation.

---

## SUBTASK 5: Verify Usage in Merge Logic

**Location**: Lines 110-111 in merge.rs

**What Needs to Change**:
Review how is_ancestor() is called to ensure our implementation matches expectations.

**Current Usage**:
```rust
let can_fast_forward = is_ancestor(&repo, their_commit_id_detached, our_commit_id)?;
let their_is_ancestor = is_ancestor(&repo, our_commit_id, their_commit_id_detached)?;
```

**Verification**:
- `can_fast_forward`: Check if their commit is reachable from our commit (we can FF to them)
- `their_is_ancestor`: Check if our commit is reachable from their commit (they're already merged)

**Why**: Ensure parameter order matches semantic expectations.

---

## DEFINITION OF DONE

- [ ] is_ancestor() performs proper graph traversal
- [ ] Returns true when ancestor relationship exists
- [ ] Returns false when no ancestry
- [ ] Handles equal commits correctly (both true)
- [ ] Fast-forward merges work correctly
- [ ] No-op merges detected when already merged
- [ ] All misleading comments removed
- [ ] Code compiles without warnings

---

## RESEARCH NOTES

### gix Revision Walking

Key API:
- `Repository::rev_walk([starting_commits])` - Create walker
- `.all()` - Walk all reachable commits
- Returns iterator over `Result<CommitInfo, Error>`
- `CommitInfo::id` - The commit ObjectId

### Ancestry Semantics

Definition: Commit A is an ancestor of commit B if there exists a path of parent links from B back to A.

Use cases in merge:
- **Fast-forward**: If HEAD is ancestor of target, just move HEAD
- **Already merged**: If target is ancestor of HEAD, no-op
- **True merge**: If neither is ancestor of other, create merge commit

### Performance Considerations

Graph traversal worst case:
- Linear history: O(n) where n is distance between commits
- Complex history: O(n) where n is total commits
- Very old ancestors may require traversing entire history

Optimization: Early termination prevents worst-case scenarios.

### Alternative: Merge-Base Approach

Could also use:
```rust
let merge_bases = gix_repo
    .rev_walk([descendant, ancestor])
    .merge_bases()
    .map_err(|e| GitError::Gix(e.into()))?;

Ok(merge_bases.iter().any(|base| base.id == ancestor))
```

This finds common ancestors. If ancestor is in merge-bases, relationship exists.

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Implement merge conflict resolution (separate feature)
- Change merge commit creation logic (separate fix if needed)

**DO**:
- Focus on fixing ancestry detection
- Use gix's revision walking correctly
- Handle errors properly
- Keep function signature unchanged
