# STUB_1: Implement Git Add File Content to Index

## OBJECTIVE

Implement actual file content addition to the git index in `src/add.rs`. Currently, the `add_files` function only validates files but does not add their content to the index using the gix APIs.

## PRIORITY

**CRITICAL** - Core git add functionality is broken

## CURRENT STATE

**File:** `src/add.rs:115`

```rust
// TODO: Actually add file content to index using appropriate gix APIs
// Current implementation only validates
// Note: A full implementation would need mutable access to the index
// which requires using open_index() instead of the shared index()
```

The function currently:
- Validates file paths exist
- Checks update_only mode constraints  
- Does NOT add file content to index
- Does NOT stage changes

## IMPLEMENTATION REQUIREMENTS

### Core API Pattern (from gitoxide research)

Based on analysis of [gix source code](../../tmp/gitoxide/gix/src/repository/index.rs), the correct approach is:

1. **Open Mutable Index**: Use `Repository::open_index()` instead of `Repository::index()`
   - Returns `gix_index::File` which is mutable
   - Provides full read/write access to index

2. **Write File as Blob**: Use `Repository::write_blob()` or `Repository::write_blob_stream()`
   - Automatically hashes file content
   - Checks if object already exists (avoids duplicates)
   - Returns object ID

3. **Add Entry to Index**: Use `State::dangerously_push_entry()`
   - Requires: stat, id, flags, mode, path
   - May break sort order (needs to be fixed)

4. **Sort Entries**: Call `State::sort_entries()`
   - Restores binary search invariant
   - Required after dangerously_push_entry

5. **Write Index**: Call `File::write()`
   - Persists index to disk with lock
   - Updates checksum

### Key Types and Methods

From [gix-index](../../tmp/gitoxide/gix-index/src/):

```rust
// gix-index::File derefs to State
impl Deref for File {
    type Target = State;
}

// Adding entries (from access/mod.rs:479)
pub fn dangerously_push_entry(
    &mut self,
    stat: entry::Stat,
    id: gix_hash::ObjectId,
    flags: entry::Flags,
    mode: entry::Mode,
    path: &BStr,
)

// Sorting entries (from access/mod.rs:501)
pub fn sort_entries(&mut self)

// Writing index (from file/write.rs:45)
pub fn write(&mut self, options: write::Options) -> Result<(), Error>
```

From [gix Repository](../../tmp/gitoxide/gix/src/repository/object.rs:194):

```rust
// Write blob from bytes (from object.rs:194)
pub fn write_blob(&self, bytes: impl AsRef<[u8]>) -> Result<Id<'_>, object::write::Error>

// Write blob from stream (from object.rs:210)
pub fn write_blob_stream(&self, bytes: impl std::io::Read) -> Result<Id<'_>, object::write::Error>

// Open mutable index (from repository/index.rs:13)
pub fn open_index(&self) -> Result<gix_index::File, worktree::open_index::Error>
```

## IMPLEMENTATION TASKS

### TASK 1: Modify Index Access Pattern

**Location:** `src/add.rs:63` (current `let index = gix_repo.index()...` line)

**Change from:**
```rust
let index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;
```

**Change to:**
```rust
let mut index = gix_repo.open_index().map_err(|e| GitError::Gix(e.into()))?;
```

**Rationale:** `open_index()` returns a mutable `gix_index::File` that can be modified and written back.

### TASK 2: Implement File Hashing and Entry Addition

**Location:** `src/add.rs:115` (replace TODO comment)

**Replace the TODO section with:**

```rust
// Read file content and write as blob to object database
let file_content = std::fs::read(&full_path).map_err(|e| {
    GitError::InvalidInput(format!(
        "Failed to read file {}: {}",
        full_path.display(),
        e
    ))
})?;

// Write blob and get object ID
let blob_id = gix_repo
    .write_blob(&file_content)
    .map_err(|e| GitError::Gix(e.into()))?;

// Get file metadata for stat info
let metadata = std::fs::metadata(&full_path).map_err(|e| {
    GitError::InvalidInput(format!(
        "Failed to get metadata for {}: {}",
        full_path.display(),
        e
    ))
})?;

// Create stat from metadata
use gix::index::entry::Stat;
let stat = Stat::from_fs(&metadata)?;

// Determine file mode
use gix::index::entry::Mode;
let mode = if gix::fs::is_executable(&metadata) {
    Mode::FILE_EXECUTABLE
} else {
    Mode::FILE
};

// Create flags
use gix::index::entry::Flags;
let flags = Flags::empty();

// Convert path to BStr for gix API
use gix::bstr::ByteSlice;
let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();

// Add entry to index
// Note: dangerously_push_entry may break sort order
index.dangerously_push_entry(
    stat,
    blob_id.detach(),
    flags,
    mode,
    path_bstr,
);
```

### TASK 3: Handle Update-Only Mode Correctly

**Location:** `src/add.rs:105-113` (existing update_only check)

**Keep existing validation:**
```rust
if update_only {
    if index.entry_by_path(path_bstr).is_none() {
        return Err(GitError::InvalidInput(format!(
            "Path not in index (update-only mode): {}",
            relative_path.display()
        )));
    }
}
```

**Note:** In update_only mode, we still need to write the new blob and update the existing entry. The validation stays, but we need to ensure we're updating, not adding.

### TASK 4: Sort Entries and Write Index

**Location:** `src/add.rs:119` (after the loop ends)

**Add before `Ok(())`:**

```rust
// Sort entries to maintain binary search invariant
// This is required after using dangerously_push_entry
index.sort_entries();

// Write index to disk
use gix::index::write::Options as WriteOptions;
index.write(WriteOptions::default()).map_err(|e| {
    GitError::Gix(e.into())
})?;
```

### TASK 5: Remove Stub Comments

**Remove these lines:**
- Line 105: `// For now, we'll just validate the entry exists if in update_only mode`
- Line 115-118: All TODO comments

## ALTERNATIVE IMPLEMENTATION: Using entry::Stat

If `Stat::from_fs()` doesn't exist, create stat manually:

```rust
use gix::index::entry::stat::{Metadata, Time};
use std::os::unix::fs::MetadataExt; // Unix-specific

let stat = Stat {
    mtime: Time {
        secs: metadata.mtime() as u32,
        nsecs: metadata.mtime_nsec() as u32,
    },
    ctime: Time {
        secs: metadata.ctime() as u32,
        nsecs: metadata.ctime_nsec() as u32,
    },
    dev: metadata.dev() as u32,
    ino: metadata.ino() as u32,
    uid: metadata.uid(),
    gid: metadata.gid(),
    size: metadata.len() as u32,
};
```

**Note:** This is Unix-specific. For cross-platform, use `Stat::default()` or find the proper gix API.

## EDGE CASES TO HANDLE

1. **Large Files**: Use `write_blob_stream()` for files > 100MB
2. **Executable Bit**: Check with `gix::fs::is_executable()` 
3. **Symlinks**: Need special handling (out of scope for this task)
4. **Update vs Add**: In update_only mode, may need to remove old entry first
5. **File Permissions**: Ensure mode is set correctly (regular vs executable)

## DEFINITION OF DONE

- [ ] File content is written to object database as blob
- [ ] Index entries are created with correct blob OID
- [ ] The `update_only` flag is respected
- [ ] Index changes are persisted to disk
- [ ] All TODO and "For now" comments removed from `src/add.rs`
- [ ] Code compiles without errors
- [ ] Proper error handling for all operations

## CODE PATTERN SUMMARY

Complete implementation pattern:

```rust
// 1. Open mutable index
let mut index = gix_repo.open_index()?;

// 2. For each file:
for path in paths {
    // 2a. Read and write blob
    let content = std::fs::read(&full_path)?;
    let blob_id = gix_repo.write_blob(&content)?;
    
    // 2b. Get file stat
    let metadata = std::fs::metadata(&full_path)?;
    let stat = Stat::from_fs(&metadata)?; // or manual creation
    
    // 2c. Determine mode
    let mode = if is_executable(&metadata) {
        Mode::FILE_EXECUTABLE
    } else {
        Mode::FILE
    };
    
    // 2d. Add entry
    index.dangerously_push_entry(
        stat,
        blob_id.detach(),
        Flags::empty(),
        mode,
        path_bstr,
    );
}

// 3. Sort and write
index.sort_entries();
index.write(WriteOptions::default())?;
```

## RELATED FILES AND RESEARCH

- [gix Repository::open_index()](../../tmp/gitoxide/gix/src/repository/index.rs#L13)
- [gix Repository::write_blob()](../../tmp/gitoxide/gix/src/repository/object.rs#L194)
- [gix-index State::dangerously_push_entry()](../../tmp/gitoxide/gix-index/src/access/mod.rs#L479)
- [gix-index State::sort_entries()](../../tmp/gitoxide/gix-index/src/access/mod.rs#L501)
- [gix-index File::write()](../../tmp/gitoxide/gix-index/src/file/write.rs#L45)
- [Example usage in gix filter](../../tmp/gitoxide/gix/src/filter.rs#L245-L265)
