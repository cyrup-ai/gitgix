# STUB_6: Implement Commit Amend and All Options

## OBJECTIVE

Implement the `amend` and `all` options in `src/commit.rs` that are currently ignored. These are core git commit features that users expect to work.

## PRIORITY

**HIGH** - Core git commit functionality

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/commit.rs` modifications

## CURRENT STATE

**File:** `src/commit.rs:113-114`

```rust
let CommitOpts {
    message,
    amend: _,      // NOT IMPLEMENTED
    all: _,        // NOT IMPLEMENTED
    author,
    committer,
} = opts;
```

Both options are destructured with underscore prefix, meaning they are ignored.

## BACKGROUND

### Git Commit --amend
Modifies the most recent commit instead of creating a new one:
- Replaces HEAD commit with new commit
- Uses same parent as previous HEAD
- Useful for fixing commit messages or adding forgotten changes
- Common workflow: `git add file.txt && git commit --amend`

### Git Commit --all
Automatically stages all modified tracked files:
- Does NOT stage untracked files
- Equivalent to `git add -u && git commit`
- Skips explicit `git add` step for convenience

## SUBTASKS

### SUBTASK 1: Implement `amend` Option

**Location:** `src/commit.rs` around line 135

**Logic:**
1. When `amend = true`:
   - Get current HEAD commit
   - Use HEAD's parent(s) as parent(s) for new commit
   - Use HEAD's tree if no changes staged (message-only amend)
   - Use new tree if changes are staged
   
2. When `amend = false`:
   - Current behavior (use HEAD as parent)

**Implementation steps:**
```rust
let parents = if amend {
    // Get HEAD commit
    let head_commit = repo.head_commit()
        .map_err(|e| GitError::Gix(e.into()))?;
    
    // Use HEAD's parents as new commit's parents
    head_commit.parent_ids()
        .map(|id| id.detach())
        .collect::<Vec<_>>()
} else {
    // Current behavior: HEAD as parent
    head_commit.into_iter().collect::<Vec<_>>()
};
```

**Edge cases to handle:**
- Amending the first commit (no parents)
- Amending when nothing is staged (message-only amend)
- Error if HEAD doesn't exist (nothing to amend)

### SUBTASK 2: Implement `all` Option

**Location:** `src/commit.rs` before writing the tree (around line 123)

**Logic:**
1. When `all = true`:
   - Get list of tracked files with modifications
   - Stage all modified tracked files
   - Then write tree
   
2. When `all = false`:
   - Current behavior (only commit staged files)

**Implementation steps:**
```rust
if all {
    // Get repository status
    let workdir = repo.workdir()
        .ok_or_else(|| GitError::InvalidInput("Cannot use --all in bare repository".to_string()))?;
    
    // Get index and iterate tracked files
    let mut index = repo.index()
        .map_err(|e| GitError::Gix(e.into()))?;
    
    // For each tracked file with modifications, add to index
    // (This may require using gix status APIs to detect modifications)
    
    // Write updated index
}
```

**Important notes:**
- Only stage TRACKED files (not untracked)
- Skip files in .gitignore
- Requires status/diff comparison between worktree and index

### SUBTASK 3: Handle Option Interactions

Consider how options interact:
- `amend = true` + `all = true`: Stage all, then amend
- Both should work together naturally
- Order matters: stage first, then commit/amend

### SUBTASK 4: Add Validation

Add appropriate validation:
- Cannot amend if no HEAD exists
- Cannot use `all` in bare repository
- Return clear error messages

### SUBTASK 5: Remove Underscore Prefixes

Update the destructuring pattern:
```rust
let CommitOpts {
    message,
    amend,        // REMOVE underscore
    all,          // REMOVE underscore
    author,
    committer,
} = opts;
```

### SUBTASK 6: Update Documentation

Add clear comments explaining:
- When `amend` modifies HEAD vs creates new commit
- What files `all` stages
- Any limitations or edge cases

## DEFINITION OF DONE

- [ ] `amend` option works correctly (replaces HEAD commit)
- [ ] `all` option works correctly (stages tracked modifications)
- [ ] Options work together (amend + all)
- [ ] Edge cases handled (first commit, bare repo, etc.)
- [ ] Underscore prefixes removed from destructuring
- [ ] Clear error messages for invalid operations
- [ ] Code compiles without errors
- [ ] NO test code written
- [ ] NO benchmark code written

## RESEARCH NOTES

### Git Amend Internals:
- New commit uses same parent(s) as HEAD
- HEAD is moved to new commit
- Old HEAD commit becomes unreachable (garbage collected later)
- Reflog preserves history of amendments

### Git All Internals:
- Equivalent to `git add --update` before commit
- Uses index/worktree comparison
- Only touches tracked files
- Respects .gitignore (won't add ignored tracked files that changed)

### Key gix APIs to investigate:
- `gix::Repository::head_commit()` - get HEAD
- `gix::Commit::parent_ids()` - get parents
- `gix::Repository::status()` or similar - for detecting modifications
- `gix::Index::add()` - stage files

## COMPLEXITY ASSESSMENT

**Estimated time:** 3-4 hours
- `amend`: ~1-2 hours (relatively straightforward)
- `all`: ~2-3 hours (requires status/diff logic)

## MINIMUM VIABLE IMPLEMENTATION

If time is limited, prioritize:
1. **amend option** (simpler, commonly used)
2. **all option** (more complex, but also common)

Both are important enough that both should be completed.

## RELATED FILES

- `src/commit.rs` (primary modification target)
- `src/add.rs` for reference on staging files
- Check for existing status/diff operations in codebase
