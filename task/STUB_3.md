# STUB_3: Complete Checkout Index Persistence

## OBJECTIVE

Add missing index write operation to `src/checkout.rs` to persist the in-memory index modifications to disk after successful checkout.

## PRIORITY

**CRITICAL** - Current implementation leaves repository in inconsistent state

## CURRENT ISSUE

The checkout implementation successfully:
- ✅ Updates working tree files
- ✅ Modifies index in-memory
- ✅ Updates HEAD reference
- ❌ **DOES NOT write index to disk** (CRITICAL BUG)

**Location:** `src/checkout.rs:104` (after collision check, before HEAD update)

## THE PROBLEM

After `gix::worktree::state::checkout()` completes (line 86-96), the index is modified in-memory but never persisted to `.git/index` file. This causes:

1. Repository inconsistency (index on disk != actual working tree state)
2. Next git operation reads stale index from disk
3. Git believes files haven't been updated
4. Potential data loss or corruption

## SOLUTION

Add index write operation using the pattern from `src/add.rs:128-134`:

```rust
// After line 104 (collision check) and BEFORE line 107 (HEAD update):

// Write updated index to disk
let index_path = repo.index_path();
let mut file = std::fs::File::create(&index_path)
    .map_err(|e| GitError::Io(e))?;

use gix::index::write::Options;
index.write_to(&mut file, Options::default())
    .map_err(|e| GitError::Gix(e.into()))?;
```

## IMPLEMENTATION NOTES

1. **Placement:** Insert after collision check (line 104) but BEFORE HEAD update (line 107)
2. **Why there:** Index must be persisted before HEAD moves to ensure atomicity
3. **Pattern reference:** See `src/add.rs:128-134` for the exact pattern
4. **No sorting needed:** Unlike `add.rs`, checkout uses `index_from_tree()` which is already sorted

## DEFINITION OF DONE

- [ ] Index write operation added after successful checkout
- [ ] Index persisted to disk before HEAD update
- [ ] Code compiles without errors
- [ ] Pattern matches add.rs implementation

## OPTIONAL ENHANCEMENT (MINOR PRIORITY)

Consider adding explicit pre-checkout validation before line 70:
- Check if working tree has uncommitted changes
- Provide clear error message before attempting checkout
- Currently relies on collision detection (works but not ideal)

This is OPTIONAL and lower priority than the critical index write issue.
