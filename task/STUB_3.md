# STUB_3: Implement Checkout Worktree Operations

## OBJECTIVE

Implement full checkout functionality in `src/checkout.rs` that updates the working tree files, not just the HEAD pointer. Currently, checkout only updates HEAD without modifying any files in the working directory.

## PRIORITY

**HIGH** - Checkout is non-functional for actual file operations

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/checkout.rs` modifications

## CURRENT STATE

**File:** `src/checkout.rs:52-61`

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

The function currently:
- Only updates HEAD pointer
- Does NOT update working tree files
- Does NOT update the index
- Does NOT handle conflicts or dirty working trees

## SUBTASKS

### SUBTASK 1: Research gix Worktree Operations

Investigate gix APIs for worktree manipulation:
- How to perform checkout operations
- How to update working tree files to match a commit
- How to handle the index during checkout
- Conflict detection and resolution APIs

**Research locations:**
- gix documentation: https://docs.rs/gix/latest/gix/
- gix::worktree module
- gix::checkout or similar modules
- Look for `checkout`, `worktree::update`, or similar APIs

### SUBTASK 2: Add Pre-Checkout Validation

Before modifying worktree, check:
- Working tree is clean (or use `force` flag)
- No uncommitted changes that would be overwritten
- No untracked files that conflict with checkout target
- Return appropriate errors if validation fails

**Location:** Before line 52 in `src/checkout.rs`

### SUBTASK 3: Implement Tree Checkout

Add logic to update working tree:
- Get the tree object from target commit
- Iterate through tree entries
- Write files to working directory with correct content
- Set proper file permissions/modes
- Handle subdirectories

**Key operations:**
1. Resolve target commit from object_id
2. Get tree from commit
3. Checkout tree to working directory

### SUBTASK 4: Update Index

Synchronize the index with checked-out tree:
- Clear current index entries
- Add entries from target tree
- Write index to disk
- Maintain index consistency

### SUBTASK 5: Handle Special Cases

Implement proper handling for:
- Executable files (preserve +x mode)
- Symlinks
- Submodules (if applicable)
- Line ending conversions (CRLF/LF)
- .gitattributes filters
- Sparse checkouts (may be out of scope)

### SUBTASK 6: Add Force and Options Support

Consider checkout options:
- Force checkout (overwrite changes)
- Quiet mode (suppress output)
- Merge mode (3-way merge on conflicts)
- Detached HEAD handling

Update function signature if needed to accept options.

### SUBTASK 7: Update HEAD (Keep Current Logic)

Keep the existing HEAD update logic but ensure it happens AFTER worktree operations succeed.

### SUBTASK 8: Remove Stub Comments

Clean up:
- Remove "For now" comment at line 52
- Remove "Full checkout would require complex worktree operations" comment
- Add clear documentation for the implementation

## DEFINITION OF DONE

- [ ] Working tree files are updated to match target commit
- [ ] Index is synchronized with checked-out tree
- [ ] HEAD is updated (existing logic)
- [ ] Pre-checkout validation prevents data loss
- [ ] File permissions and modes are preserved
- [ ] All stub comments removed
- [ ] Code compiles without errors
- [ ] NO test code written
- [ ] NO benchmark code written

## RESEARCH NOTES

### Git Checkout Behavior:
1. Validates working tree is clean (unless --force)
2. Reads tree from target commit
3. Updates index to match target tree
4. Updates working tree files
5. Updates HEAD reference

### Potential Issues:
- Large repositories need efficient checkout
- Binary files need proper handling
- Must not corrupt repository on errors
- Should be atomic where possible

### Key gix APIs to investigate:
- `gix::Repository::worktree()` for worktree access
- `gix::Commit::tree()` to get tree from commit
- `gix::worktree::checkout()` or similar
- `gix::index::State` for index operations
- Check for high-level checkout APIs before implementing low-level

## IMPLEMENTATION STRATEGY

1. Check if gix provides high-level checkout API (preferred)
2. If yes, integrate it with proper error handling
3. If no, implement tree traversal and file writing
4. Add validation before operations
5. Ensure atomicity and error recovery

## RELATED FILES

- `src/checkout.rs` (primary modification target)
- `src/add.rs` for index operation patterns
- Check for existing worktree operations in codebase

## COMPLEXITY ASSESSMENT

This is a moderately complex task but achievable in one session:
- If gix has high-level checkout API: ~2-3 hours
- If implementing from scratch: ~4-6 hours

Focus on the simplest correct implementation first. Advanced features (merge mode, sparse checkout) can be future enhancements.

## MINIMUM VIABLE IMPLEMENTATION

For single-session completion, focus on:
1. Basic file checkout (read tree, write files)
2. Index update
3. HEAD update (already done)
4. Simple validation (is working tree clean?)

Skip if time-constrained:
- Advanced conflict resolution
- Sparse checkout
- Submodule handling
- Complex .gitattributes filters
