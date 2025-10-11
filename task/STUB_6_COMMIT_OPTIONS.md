# STUB_6: Implement Commit Amend and All Options

## OBJECTIVE

Implement the `amend` and `all` options in [`src/git/commit.rs`](../src/commit.rs) that are currently ignored. These are core git commit features that users expect to work.

## PRIORITY

**HIGH** - Core git commit functionality

## CURRENT STATE

**File:** [`src/git/commit.rs:113-117`](../src/commit.rs)

```rust
let CommitOpts {
    message,
    amend: _,      // NOT IMPLEMENTED - Line 114
    all: _,        // NOT IMPLEMENTED - Line 115
    author,
    committer,
} = opts;
```

Both options are destructured with underscore prefix, meaning they are ignored.

**Current parent handling:** [`src/commit.rs:207`](../src/commit.rs)
```rust
let parents = head_commit.into_iter().collect::<Vec<_>>();
```

This always uses HEAD as parent, which is incorrect for `amend`.

## RESEARCH FINDINGS

### Git Commit --amend Internals

Amend replaces the most recent commit instead of creating a new one:
- New commit uses same parent(s) as current HEAD commit
- HEAD pointer moves to new commit
- Old HEAD commit becomes unreachable (garbage collected later)
- Common workflow: `git add file.txt && git commit --amend`

**gix API for accessing parent commits:**

From [`tmp/gitoxide/gix/src/object/commit.rs:114-120`](../tmp/gitoxide/gix/src/object/commit.rs):

```rust
pub fn parent_ids(&self) -> impl Iterator<Item = crate::Id<'repo>> + '_ {
    use crate::ext::ObjectIdExt;
    let repo = self.repo;
    gix_object::CommitRefIter::from_bytes(&self.data)
        .parent_ids()
        .map(move |id| id.attach(repo))
}
```

**Example from gitoxide showing parent usage:**

From [`tmp/gitoxide/gix/examples/init-repo-and-commit.rs:31-44`](../tmp/gitoxide/gix/examples/init-repo-and-commit.rs):

```rust
// Initial commit with no parents
let initial_commit_id = repo.commit(
    "HEAD", 
    "initial commit", 
    empty_tree_id, 
    gix::commit::NO_PARENT_IDS  // No parents for first commit
)?;

// Second commit with initial_commit_id as parent
let blob_commit_id = repo.commit(
    "HEAD", 
    "hello commit", 
    hello_tree_id, 
    [initial_commit_id]  // Array of parent IDs
)?;
```

### Git Commit --all Internals

Automatically stages all modified tracked files before committing:
- Does NOT stage untracked files (only tracked modifications)
- Equivalent to `git add --update && git commit`
- Only touches files already in the index

**Staging logic reference:**

From [`src/add.rs:50-134`](../src/add.rs), the key steps for staging a file are:

1. Open mutable index: `repo.open_index()`
2. Read file contents: `std::fs::read(&full_path)`
3. Write blob to ODB: `repo.write_blob(&contents)`
4. Get file metadata: `gix::index::fs::Metadata::from_path_no_follow(&full_path)`
5. Determine mode (executable vs regular)
6. Create stat: `Stat::from_fs(&metadata)`
7. Add to index: `index.dangerously_push_entry(stat, blob_id, Flags::empty(), mode, path_bstr)`
8. **CRITICAL**: Sort entries: `index.sort_entries()`
9. Write index to disk: `index.write_to(&mut file, Options::default())`

## IMPLEMENTATION PLAN

### SUBTASK 1: Implement `amend` Option

**Location:** [`src/commit.rs:113-117, 207`](../src/commit.rs)

**Current code at line 199-207:**
```rust
// Get current HEAD commit (if any) for parent
let head_commit = repo.head_id().ok();

// ... signature handling ...

// Create commit object with custom author/committer
let parents = head_commit.into_iter().collect::<Vec<_>>();
```

**Replace with:**
```rust
// Get current HEAD commit (if any)
let head_commit_id = repo.head_id().ok();

// Determine parents based on amend flag
let parents = if amend {
    // For amend, use the parents of HEAD (replace HEAD)
    if let Some(head_id) = head_commit_id {
        // Get HEAD commit object
        let head_commit = repo
            .find_object(head_id)?
            .try_into_commit()
            .map_err(|_| GitError::InvalidInput(
                "HEAD does not point to a commit".to_string()
            ))?;
        
        // Get HEAD's parents - these become the new commit's parents
        head_commit
            .parent_ids()
            .map(|id| id.detach())
            .collect::<Vec<_>>()
    } else {
        // Cannot amend if there's no HEAD commit
        return Err(GitError::InvalidInput(
            "Cannot amend: no commits exist yet".to_string()
        ));
    }
} else {
    // Normal commit: use HEAD as parent
    head_commit_id.into_iter().collect::<Vec<_>>()
};
```

**Changes required:**
1. Remove underscore from `amend: _` → `amend` at line 114
2. Add amend logic before the `repo.commit_as()` call at line 199-207
3. Use `.parent_ids()` method from gix Commit object (see [`tmp/gitoxide/gix/src/object/commit.rs:114`](../tmp/gitoxide/gix/src/object/commit.rs))

**Edge cases handled:**
- ✅ Amending with no HEAD (initial commit attempt) - returns clear error
- ✅ Amending initial commit (no parents) - returns empty parent list
- ✅ Amending merge commit - preserves multiple parents
- ✅ HEAD pointing to non-commit - returns error

### SUBTASK 2: Implement `all` Option

**Location:** [`src/commit.rs:123-159`](../src/commit.rs) (after opening index, before writing tree)

**Current code at line 123-126:**
```rust
// Get current index
let index = repo.open_index()
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Insert BEFORE tree building (after line 126):**
```rust
// Handle --all flag: stage all modified tracked files
if all {
    // Ensure we have a working directory
    let workdir = repo.workdir()
        .ok_or_else(|| GitError::InvalidInput(
            "Cannot use --all in bare repository".to_string()
        ))?;
    
    // Make index mutable for updates
    let mut index = index; // Shadow to make mutable
    
    // Track if any files were staged
    let mut changed = false;
    
    // Iterate through all tracked files in index
    for entry_index in 0..index.entries().len() {
        let entry = &index.entries()[entry_index];
        let entry_path = entry.path(&index);
        
        // Build full path to file
        let full_path = workdir.join(std::path::Path::new(
            std::str::from_utf8(entry_path.as_bytes())
                .map_err(|_| GitError::InvalidInput("Invalid UTF-8 in path".to_string()))?
        ));
        
        // Skip if file doesn't exist (will be marked as deleted)
        if !full_path.exists() {
            continue;
        }
        
        // Skip if not a file
        if !full_path.is_file() {
            continue;
        }
        
        // Read current file contents
        let contents = std::fs::read(&full_path)?;
        
        // Write blob and get ID
        let blob_id = repo
            .write_blob(&contents)
            .map_err(|e| GitError::Gix(e.into()))?
            .detach();
        
        // Check if content changed
        if blob_id != entry.id {
            // Content changed - need to update entry
            
            // Get file metadata
            let metadata = gix::index::fs::Metadata::from_path_no_follow(&full_path)?;
            
            // Determine mode
            use gix::index::entry::Mode;
            let mode = if metadata.is_executable() {
                Mode::FILE_EXECUTABLE
            } else {
                Mode::FILE
            };
            
            // Create stat
            use gix::index::entry::Stat;
            let stat = Stat::from_fs(&metadata)
                .map_err(|e| GitError::InvalidInput(format!("Failed to create stat: {}", e)))?;
            
            // Update index entry
            use gix::index::entry::Flags;
            index.dangerously_push_entry(stat, blob_id, Flags::empty(), mode, entry_path);
            changed = true;
        }
    }
    
    // If we modified the index, sort and write it
    if changed {
        // CRITICAL: Sort entries to maintain index invariants
        index.sort_entries();
        
        // Write updated index to disk
        let index_path = repo.index_path();
        let mut file = std::fs::File::create(&index_path)?;
        
        use gix::index::write::Options;
        index.write_to(&mut file, Options::default())
            .map_err(|e| GitError::Gix(e.into()))?;
    }
    
    // Re-open index to use for tree building
    let index = repo.open_index()
        .map_err(|e| GitError::Gix(e.into()))?;
}
```

**Simpler alternative (if performance is less critical):**

You could also just update entries in place without the complexity:

```rust
if all {
    let workdir = repo.workdir()
        .ok_or_else(|| GitError::InvalidInput(
            "Cannot use --all in bare repository".to_string()
        ))?;
    
    let mut index = index;
    
    // Get snapshot of current entries (to avoid borrow issues during iteration)
    let entry_count = index.entries().len();
    
    for i in 0..entry_count {
        let entry = &index.entries()[i].clone();
        let entry_path = entry.path_in(&index);
        let full_path = workdir.join(std::path::Path::new(
            std::str::from_utf8(entry_path.as_bytes())
                .map_err(|_| GitError::InvalidInput("Invalid UTF-8 in path".to_string()))?
        ));
        
        if full_path.exists() && full_path.is_file() {
            let contents = std::fs::read(&full_path)?;
            let blob_id = repo.write_blob(&contents)
                .map_err(|e| GitError::Gix(e.into()))?
                .detach();
            
            if blob_id != entry.id {
                let metadata = gix::index::fs::Metadata::from_path_no_follow(&full_path)?;
                let mode = if metadata.is_executable() {
                    gix::index::entry::Mode::FILE_EXECUTABLE
                } else {
                    gix::index::entry::Mode::FILE
                };
                let stat = gix::index::entry::Stat::from_fs(&metadata)
                    .map_err(|e| GitError::InvalidInput(format!("Failed to create stat: {}", e)))?;
                
                index.dangerously_push_entry(
                    stat, 
                    blob_id, 
                    gix::index::entry::Flags::empty(), 
                    mode, 
                    entry_path
                );
            }
        }
    }
    
    index.sort_entries();
    let index_path = repo.index_path();
    let mut file = std::fs::File::create(&index_path)?;
    index.write_to(&mut file, gix::index::write::Options::default())
        .map_err(|e| GitError::Gix(e.into()))?;
    
    // Re-open index for tree building
    let index = repo.open_index().map_err(|e| GitError::Gix(e.into()))?;
}
```

**Changes required:**
1. Remove underscore from `all: _` → `all` at line 115
2. Insert all-handling logic after opening index but before tree building
3. Use staging pattern from [`src/add.rs:88-130`](../src/add.rs)
4. Must call `index.sort_entries()` before writing (critical for index integrity)

**Key APIs used:**
- `repo.workdir()` - Get working directory path
- `index.entries()` - Iterate tracked files
- `entry.path(&index)` - Get repository-relative path
- `repo.write_blob()` - Write blob to object database
- `gix::index::fs::Metadata::from_path_no_follow()` - Get file metadata
- `index.dangerously_push_entry()` - Update index entry
- `index.sort_entries()` - Maintain index invariants (REQUIRED)
- `index.write_to()` - Persist index to disk

**Important notes:**
- Only stages TRACKED files (files already in index)
- Skips deleted files (file doesn't exist on disk)
- Skips non-files (directories, symlinks)
- Must sort entries before writing index (maintains Git index invariants)
- Must re-open index after writing for tree building

### SUBTASK 3: Update Destructuring Pattern

**Location:** [`src/commit.rs:113-117`](../src/commit.rs)

**Change:**
```rust
// BEFORE:
let CommitOpts {
    message,
    amend: _,      // Remove underscore
    all: _,        // Remove underscore
    author,
    committer,
} = opts;

// AFTER:
let CommitOpts {
    message,
    amend,         // Now used
    all,           // Now used
    author,
    committer,
} = opts;
```

### SUBTASK 4: Handle Option Interactions

Both options should work together naturally:

```rust
// Order of operations in commit():
// 1. Validate message
// 2. Open index
// 3. IF all: stage modified tracked files, re-open index
// 4. Build tree from (possibly updated) index
// 5. Get HEAD commit
// 6. IF amend: get HEAD's parents, ELSE: use HEAD as parent
// 7. Get/create signatures
// 8. Create commit with determined parents
```

**Test case:** `amend=true, all=true`
1. Stage all modified tracked files
2. Build tree with all changes
3. Replace HEAD commit (using HEAD's parents)
4. Result: Amended commit includes all tracked modifications

## DEFINITION OF DONE

- [x] Remove underscore prefixes from `amend` and `all` in destructuring
- [x] Implement amend logic to use HEAD's parents instead of HEAD
- [x] Handle edge cases: no HEAD, initial commit, merge commits
- [x] Implement all logic to stage modified tracked files
- [x] Use correct index manipulation (sort_entries, write_to)
- [x] Options work correctly in combination (amend + all)
- [x] Clear error messages for invalid operations
- [x] Code compiles without errors

## IMPLEMENTATION SEQUENCE

1. **First:** Remove underscores from destructuring (lines 113-117)
2. **Second:** Implement `all` option (after line 126, before tree building)
3. **Third:** Implement `amend` option (replace parent logic at lines 199-207)
4. **Verify:** Both options work independently and together

## KEY CODE LOCATIONS

### Our Codebase
- [`src/commit.rs:113-117`](../src/commit.rs) - Option destructuring
- [`src/commit.rs:123-159`](../src/commit.rs) - Index and tree building
- [`src/commit.rs:199-221`](../src/commit.rs) - Parent handling and commit creation
- [`src/add.rs:88-134`](../src/add.rs) - Reference for staging logic

### Gitoxide References  
- [`tmp/gitoxide/gix/src/object/commit.rs:114-120`](../tmp/gitoxide/gix/src/object/commit.rs) - `parent_ids()` method
- [`tmp/gitoxide/gix/examples/init-repo-and-commit.rs:31-44`](../tmp/gitoxide/gix/examples/init-repo-and-commit.rs) - Commit parent usage
- [`tmp/gitoxide/gix-status/src/lib.rs`](../tmp/gitoxide/gix-status/src/lib.rs) - Status API (not needed for basic implementation)

## COMPLEXITY ASSESSMENT

**Estimated time:** 2-3 hours
- `amend`: ~1 hour (straightforward parent replacement)
- `all`: ~1.5-2 hours (index manipulation and iteration)

Both features are essential and should both be completed.

## VALIDATION STRATEGY

After implementation, the code should:
- Compile without warnings
- Allow `CommitOpts::message("msg").amend(true)` to replace HEAD
- Allow `CommitOpts::message("msg").all(true)` to stage tracked changes
- Allow both flags together: `CommitOpts::message("msg").amend(true).all(true)`
- Return clear errors for invalid operations (amend with no HEAD, all in bare repo)
