# COMMIT_1: Fix Commit to Use Index Tree Instead of Parent Tree

**OBJECTIVE**: Replace the broken commit implementation that reuses parent tree with code that creates tree from current index state.

**PRIORITY**: CRITICAL - Commits currently ignore all staged changes.

---

## SUBTASK 1: Remove Parent Tree Reuse Logic

**Location**: `src/commit.rs:128-136`

**Current Code**:
```rust
// Create tree from index - we need to write it as a tree object
// Since we can't call write_tree on the shared index, we'll use the tree from HEAD as a simplified approach
// A proper implementation would need to handle index state changes
let tree_id = if let Ok(head) = gix_repo.head_commit() {
    head.tree_id().map_err(|e| GitError::Gix(Box::new(e)))?.detach()
} else {
    // Empty repo - create an empty tree
    gix_repo.write_object(&gix::objs::Tree::empty()).map_err(|e| GitError::Gix(Box::new(e)))?.detach()
};
```

**What Needs to Change**:
Delete this entire block. It's fundamentally wrong.

**Why**: This reuses the parent commit's tree, ignoring all staged changes from git add.

---

## SUBTASK 2: Write Tree from Index

**Location**: Replace code from SUBTASK 1

**What Needs to Change**:
Create tree from current index state.

**Implementation**:
```rust
// Get current index
let mut index = gix_repo.index()
    .map_err(|e| GitError::Gix(e.into()))?;

// Write index as tree object
let tree_id = index.write_tree()
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Why**: This captures the actual staged changes from the index, which is what commit should do.

---

## SUBTASK 3: Handle Empty Repository Case

**Location**: Add after SUBTASK 2 implementation

**What Needs to Change**:
Ensure empty repository (no HEAD) works correctly.

**Implementation**:
```rust
// For first commit in repo, write_tree() should still work
// The tree may be empty, which is fine for initial commit
// No special handling needed - write_tree() handles this
```

**Why**: First commit in repository has no parent, but write_tree() handles this naturally.

---

## SUBTASK 4: Remove Misleading Comments

**Location**: Lines 125-130

**What Needs to Change**:
Delete comments about "simplified approach" and "proper implementation would need".

**Why**: Code now uses the proper implementation.

---

## SUBTASK 5: Verify Parent Handling Remains Correct

**Location**: Line 139 (head_commit variable)

**What Needs to Change**:
Ensure parent commit detection still works correctly for non-initial commits.

**Current Code** (should remain):
```rust
// Get current HEAD commit (if any) for parent
let head_commit = gix_repo.head_id().ok();
```

**Verification**: This is correct - it's used for setting parent, not for tree.

**Why**: Parent commit and tree commit are separate concepts. Parent determines lineage, tree determines content.

---

## DEFINITION OF DONE

- [ ] Commits capture staged changes from index
- [ ] Empty repository first commit works
- [ ] Subsequent commits work with parent
- [ ] Tree is created from index, not parent
- [ ] All misleading comments removed
- [ ] Code compiles without warnings
- [ ] `git log` shows commits with correct content
- [ ] Staged files appear in commit

---

## RESEARCH NOTES

### gix Index Tree Writing
Key method:
- `Index::write_tree()` - Writes index contents as tree object, returns ObjectId

This is the core operation that git-add + git-commit workflow depends on:
1. `git add` modifies index entries
2. `git commit` calls write_tree() on index
3. write_tree() creates tree from index state
4. commit object references that tree

### Tree vs Parent
Critical distinction:
- **Tree**: Content snapshot (what files/content exist in this commit)
- **Parent**: Commit lineage (which commit came before this one)

A commit has:
- One tree (content)
- Zero or more parents (lineage)

### Error Handling
`write_tree()` can fail if:
- Index is corrupted
- Object database is read-only
- Disk full

All failures should be propagated as GitError::Gix.

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Implement amend functionality (separate task)
- Implement --all functionality (separate task)

**DO**:
- Focus on fixing core tree creation
- Maintain existing signature handling
- Preserve parent commit logic
- Keep changes minimal and focused
