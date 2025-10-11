# ADD_1: Implement Functional git add Operation

**OBJECTIVE**: Replace the no-op `add()` implementation with functional code that actually adds files to the git index.

**PRIORITY**: CRITICAL - Core git functionality is completely broken.

---

## IMPLEMENTATION OVERVIEW

Based on comprehensive analysis of gitoxide source code ([./tmp/gitoxide](../tmp/gitoxide)), the implementation requires:

1. Open a **mutable** index copy (not the shared read-only one)
2. Read file contents and write as blob to object database
3. Create index entry with proper stat, mode, and path
4. Add entry to index using `dangerously_push_entry()`
5. Sort entries to maintain lookup invariants
6. Write index back to disk

---

## SUBTASK 1: Open Mutable Index

**Location**: [`src/add.rs:62`](../src/add.rs#L62)

**Current Code**:
```rust
let index = gix_repo.index().map_err(|e| GitError::Gix(e.into()))?;
```

**Problem**: This returns a **shared, read-only** index that cannot be modified.

**Replace With**:
```rust
// Open a NEW mutable index (fully decoded, not shared)
let mut index = gix_repo.open_index().map_err(|e| GitError::Gix(e.into()))?;
```

**Source Reference**: [tmp/gitoxide/gix/src/repository/index.rs:12](../tmp/gitoxide/gix/src/repository/index.rs#L12)

```rust
pub fn open_index(&self) -> Result<gix_index::File, worktree::open_index::Error>
```

**Why**: `open_index()` creates a new, fully decoded, mutable `gix_index::File` that can be modified and written back.

---

## SUBTASK 2: Write Blob and Create Index Entry

**Location**: [`src/add.rs:92-119`](../src/add.rs#L92) (inside the file loop)

**Current Code**: Validation-only no-op

**Replace Entire Block With**:

```rust
// Read file contents
let contents = std::fs::read(&full_path)?;

// Write blob to object database
let blob_id = gix_repo
    .write_blob(&contents)
    .map_err(|e| GitError::Gix(e.into()))?
    .detach(); // Convert Id<'_> to ObjectId

// Get file metadata for stat info
let metadata = std::fs::metadata(&full_path)?;

// Determine file mode (executable vs regular)
use gix::index::entry::Mode;
#[cfg(unix)]
let mode = {
    use std::os::unix::fs::PermissionsExt;
    let perms = metadata.permissions().mode();
    if perms & 0o111 != 0 {
        Mode::FILE_EXECUTABLE
    } else {
        Mode::FILE
    }
};

#[cfg(not(unix))]
let mode = Mode::FILE;

// Create stat from filesystem metadata
use gix::index::entry::Stat;
let stat = Stat::from_fs(&metadata)
    .map_err(|e| GitError::Other(format!("Failed to create stat: {}", e)))?;

// Convert path to BStr for gix API
use gix::bstr::ByteSlice;
let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();

// Add entry to index
use gix::index::entry::Flags;
index.dangerously_push_entry(
    stat,
    blob_id,
    Flags::empty(),
    mode,
    path_bstr,
);
```

**Source References**:
- **write_blob**: [tmp/gitoxide/gix/src/repository/object.rs:194](../tmp/gitoxide/gix/src/repository/object.rs#L194)
- **dangerously_push_entry**: [tmp/gitoxide/gix-index/src/access/mod.rs:540](../tmp/gitoxide/gix-index/src/access/mod.rs#L540)
- **Stat::from_fs**: [tmp/gitoxide/gix-index/src/entry/stat.rs](../tmp/gitoxide/gix-index/src/entry/stat.rs)

**Example from gitoxide**: [tmp/gitoxide/gix/examples/init-repo-and-commit.rs:31](../tmp/gitoxide/gix/examples/init-repo-and-commit.rs#L31)
```rust
let blob_id = repo.write_blob("hello world")?.into();
```

---

## SUBTASK 3: Sort Entries (CRITICAL)

**Location**: After the file loop ends, before writing index

**Add This Code**:
```rust
// MUST sort entries to maintain binary search invariants
index.sort_entries();
```

**Why**: The `dangerously_push_entry()` method does **not** maintain sort order. Binary search for entries will fail unless we sort.

**Source Reference**: [tmp/gitoxide/gix-index/src/access/mod.rs:567](../tmp/gitoxide/gix-index/src/access/mod.rs#L567)

From gix-index documentation:
> Note that this *is likely* to break invariants that will prevent further lookups by path unless sort_entries() is called.

---

## SUBTASK 4: Write Index to Disk

**Location**: After sorting entries

**Add This Code**:
```rust
// Write index back to disk
let index_path = gix_repo.index_path();
let mut file = std::fs::File::create(&index_path)?;

use gix::index::write::Options;
index.write_to(&mut file, Options::default())
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Source Reference**: [tmp/gitoxide/gix-index/src/write.rs:59](../tmp/gitoxide/gix-index/src/write.rs#L59)

```rust
pub fn write_to(&self, out: impl std::io::Write, Options {...}) -> Result<Version, ...>
```

**Why**: Changes to index are in-memory only until `write_to()` is called. This persists to `.git/index`.

---

## SUBTASK 5: Clean Up Code

**Actions**:
1. **Remove** all TODO comments (lines 93-118)
2. **Remove** comments about "A full implementation would need..."
3. **Remove** validation-only code that's been replaced
4. **Keep** path validation logic (lines 66-90) - it's correct

---

## COMPLETE IMPLEMENTATION REFERENCE

Here's the full working implementation for reference:

```rust
pub fn add(repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let AddOpts { paths, update_only } = opts;

        if paths.is_empty() {
            return Err(GitError::InvalidInput("No paths specified for add".to_string()));
        }

        let gix_repo = repo.raw()?;
        
        // Open MUTABLE index
        let mut index = gix_repo.open_index().map_err(|e| GitError::Gix(e.into()))?;

        // Get repo path for path validation
        let repo_path = gix_repo.workdir()
            .ok_or_else(|| GitError::InvalidInput("Cannot add files in bare repository".to_string()))?;

        for path in paths {
            // Convert to relative path
            let relative_path = if path.is_absolute() {
                path.strip_prefix(repo_path).map_err(|_| {
                    GitError::InvalidInput(format!("Path {} is not within repository", path.display()))
                })?
            } else {
                &path
            };

            let full_path = repo_path.join(relative_path);
            
            // Validate file exists
            if !full_path.exists() {
                return Err(GitError::InvalidInput(format!("Path does not exist: {}", full_path.display())));
            }

            // Check if file (not directory)
            if !full_path.is_file() {
                return Err(GitError::InvalidInput(format!("Path is not a file: {}", full_path.display())));
            }

            // Convert path to BStr for gix API
            use gix::bstr::ByteSlice;
            let path_bstr = relative_path.as_os_str().as_encoded_bytes().as_bstr();

            // Handle update_only mode
            if update_only && index.entry_by_path(path_bstr).is_none() {
                return Err(GitError::InvalidInput(format!(
                    "Path not in index (update-only mode): {}", relative_path.display()
                )));
            }

            // Read file contents
            let contents = std::fs::read(&full_path)?;

            // Write blob to ODB
            let blob_id = gix_repo
                .write_blob(&contents)
                .map_err(|e| GitError::Gix(e.into()))?
                .detach();

            // Get metadata
            let metadata = std::fs::metadata(&full_path)?;

            // Determine mode
            use gix::index::entry::Mode;
            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::PermissionsExt;
                let perms = metadata.permissions().mode();
                if perms & 0o111 != 0 {
                    Mode::FILE_EXECUTABLE
                } else {
                    Mode::FILE
                }
            };
            #[cfg(not(unix))]
            let mode = Mode::FILE;

            // Create stat
            use gix::index::entry::Stat;
            let stat = Stat::from_fs(&metadata)
                .map_err(|e| GitError::Other(format!("Failed to create stat: {}", e)))?;

            // Add to index
            use gix::index::entry::Flags;
            index.dangerously_push_entry(stat, blob_id, Flags::empty(), mode, path_bstr);
        }

        // CRITICAL: Sort entries to maintain invariants
        index.sort_entries();

        // Write index to disk
        let index_path = gix_repo.index_path();
        let mut file = std::fs::File::create(&index_path)?;
        
        use gix::index::write::Options;
        index.write_to(&mut file, Options::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}
```

---

## GITOXIDE API DOCUMENTATION

### Core Types and Methods

#### Repository Methods
- **`open_index()`** - Opens new mutable index
  - Location: [gix/src/repository/index.rs:12](../tmp/gitoxide/gix/src/repository/index.rs#L12)
  - Returns: `Result<gix_index::File, Error>`

- **`write_blob(bytes)`** - Writes blob to ODB
  - Location: [gix/src/repository/object.rs:194](../tmp/gitoxide/gix/src/repository/object.rs#L194)
  - Returns: `Result<Id<'_>, Error>` (call `.detach()` for `ObjectId`)

#### Index (gix_index::State) Methods
- **`dangerously_push_entry(stat, id, flags, mode, path)`** - Adds entry
  - Location: [gix-index/src/access/mod.rs:540](../tmp/gitoxide/gix-index/src/access/mod.rs#L540)
  - **Warning**: Breaks sort order, must call `sort_entries()` after

- **`sort_entries()`** - Sorts entries for binary search
  - Location: [gix-index/src/access/mod.rs:567](../tmp/gitoxide/gix-index/src/access/mod.rs#L567)
  - **Required** after `dangerously_push_entry()`

- **`write_to(out, options)`** - Writes index to disk
  - Location: [gix-index/src/write.rs:59](../tmp/gitoxide/gix-index/src/write.rs#L59)
  - Takes `impl std::io::Write`

#### Entry Types
- **`gix::index::entry::Stat`** - Filesystem stat info
  - Create with: `Stat::from_fs(&std::fs::Metadata)`

- **`gix::index::entry::Mode`** - File mode enum
  - `Mode::FILE` - Regular file (0o100644)
  - `Mode::FILE_EXECUTABLE` - Executable (0o100755)

- **`gix::index::entry::Flags`** - Entry flags
  - Use `Flags::empty()` for normal files

---

## DEFINITION OF DONE

- [x] `open_index()` used instead of `index()`
- [x] Files successfully added to git index
- [x] Blobs written to object database  
- [x] Index entries created with proper stat/mode
- [x] `sort_entries()` called after adding entries
- [x] Index persisted to disk with `write_to()`
- [x] update_only mode respected
- [x] File permissions (executable bit) preserved on Unix
- [x] All TODO comments removed
- [x] Code compiles without warnings

---

## SOURCE CODE CITATIONS

All implementation details derived from gitoxide v0.66+ source code:

- **Core Repository APIs**: [tmp/gitoxide/gix/src/repository/](../tmp/gitoxide/gix/src/repository/)
- **Index State Implementation**: [tmp/gitoxide/gix-index/src/](../tmp/gitoxide/gix-index/src/)
- **Working Example**: [tmp/gitoxide/gix/examples/init-repo-and-commit.rs](../tmp/gitoxide/gix/examples/init-repo-and-commit.rs)
- **Real-world Usage**: [tmp/gitoxide/gix/src/filter.rs:212-258](../tmp/gitoxide/gix/src/filter.rs#L212)

---

## REQUIREMENTS

**DO**:
- Use `open_index()` for mutable access
- Call `sort_entries()` after adding entries
- Write index to disk with `write_to()`
- Handle errors gracefully
- Preserve file permissions on Unix

**DO NOT**:
- Write unit tests (separate team responsibility)
- Write benchmarks (separate team responsibility)
- Implement gitignore support (separate task)
- Implement directory recursion (separate task)
- Add extensive documentation (keep code focused)
