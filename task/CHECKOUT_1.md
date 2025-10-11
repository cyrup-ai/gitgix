# CHECKOUT_1: Implement Worktree Update in Checkout Operation

**OBJECTIVE**: Extend checkout to update working directory files, not just move HEAD reference.

**PRIORITY**: CRITICAL - Users expect files to change when checking out.

---

## SUBTASK 1: Understand Current Implementation

**Location**: `src/checkout.rs:34-64`

**Current Code**:
```rust
// For now, this is a simplified implementation that updates HEAD
// Full checkout would require complex worktree operations

// Update HEAD to point to the target using high-level API
gix_repo.reference(
    "HEAD",
    object_id,
    gix::refs::transaction::PreviousValue::Any,
    format!("checkout: moving from HEAD to {}", reference),
).map_err(|e| GitError::Gix(e.into()))?;
```

**What Needs to Change**:
Keep HEAD update, but add worktree checkout before it.

**Why**: Current implementation is incomplete - HEAD moves but files don't change.

---

## SUBTASK 2: Get Commit and Tree Objects

**Location**: After line 50 (after resolving object_id)

**What Needs to Change**:
Add code to get commit and extract its tree.

**Implementation**:
```rust
// Get the commit object
let commit = gix_repo
    .find_object(object_id)
    .map_err(|e| GitError::Gix(e.into()))?
    .try_into_commit()
    .map_err(|_| GitError::InvalidInput("Reference does not point to a commit".to_string()))?;

// Get the tree from the commit
let tree_id = commit.tree_id()
    .map_err(|e| GitError::Gix(e.into()))?;

let tree = gix_repo
    .find_object(tree_id)
    .map_err(|e| GitError::Gix(e.into()))?
    .into_tree();
```

**Why**: Need tree object to checkout files into worktree.

---

## SUBTASK 3: Get Worktree Handle

**Location**: After SUBTASK 2

**What Needs to Change**:
Get worktree, error if bare repository.

**Implementation**:
```rust
// Get worktree (fails on bare repository)
let mut worktree = gix_repo
    .worktree()
    .ok_or_else(|| GitError::InvalidInput(
        "Cannot checkout files in bare repository".to_string()
    ))?;
```

**Why**: Bare repositories have no working directory to checkout into.

---

## SUBTASK 4: Perform Worktree Checkout

**Location**: After SUBTASK 3, before HEAD update

**What Needs to Change**:
Add worktree checkout operation.

**Implementation**:
```rust
// Prepare checkout options
let mut checkout_opts = gix::worktree::state::checkout::Options::default();

if force {
    // Force mode: overwrite local changes
    checkout_opts.overwrite_existing = true;
    checkout_opts.keep_going = true;
} else {
    // Normal mode: fail if local changes exist
    checkout_opts.overwrite_existing = false;
}

// Perform checkout
worktree
    .checkout(&tree, checkout_opts)
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Why**: This actually writes tree contents to working directory.

---

## SUBTASK 5: Keep HEAD Update

**Location**: After SUBTASK 4

**Current Code** (keep this):
```rust
// Update HEAD to point to the target using high-level API
gix_repo.reference(
    "HEAD",
    object_id,
    gix::refs::transaction::PreviousValue::Any,
    format!("checkout: moving from HEAD to {}", reference),
).map_err(|e| GitError::Gix(e.into()))?;
```

**What Needs to Change**: Nothing, but move comment.

**Why**: HEAD update is still needed, but now happens after worktree update.

---

## SUBTASK 6: Remove Misleading Comments

**Location**: Lines 52-53

**What Needs to Change**:
Delete comment about "simplified implementation" and "complex worktree operations".

**Why**: Code now performs full worktree checkout.

---

## DEFINITION OF DONE

- [ ] Working directory files are updated during checkout
- [ ] HEAD is moved to target reference
- [ ] Force flag properly overwrites local changes
- [ ] Bare repositories return clear error
- [ ] Comments about incomplete implementation removed
- [ ] Code compiles without warnings
- [ ] Files in working directory match checked-out commit

---

## RESEARCH NOTES

### gix Worktree Checkout API

Key types and methods:
- `Repository::worktree()` - Returns `Option<Worktree>`
- `Worktree::checkout(&Tree, Options)` - Updates working directory
- `gix::worktree::state::checkout::Options` - Configuration for checkout behavior

### Checkout Options

Fields to configure:
- `overwrite_existing: bool` - Whether to overwrite modified files
- `keep_going: bool` - Continue on errors vs fail fast
- `force: bool` - Equivalent to `git checkout --force`

### Operation Order

Correct sequence:
1. Resolve reference to commit
2. Get tree from commit
3. Checkout tree to worktree (updates files)
4. Update HEAD reference (updates current branch)

This order ensures working directory is updated before HEAD moves.

### Error Cases

Handle these scenarios:
- Bare repository (no worktree) - return clear error
- Uncommitted changes with force=false - let gix handle
- Invalid reference - already handled by rev_parse
- Permission errors - propagate from gix

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Implement branch creation during checkout (separate feature)
- Implement submodule checkout (separate feature)

**DO**:
- Focus on basic worktree file updates
- Use force flag to control overwrite behavior
- Return clear errors for bare repositories
- Keep HEAD update logic intact
