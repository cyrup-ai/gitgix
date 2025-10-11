# Complete Checkout Implementation Plan

## Based on Definitive Reading of gitoxide Source Code

This plan is based on reading the ACTUAL gitoxide source code, not conjecture:
- `gix-worktree-state/src/checkout/function.rs` (154 lines)
- `gix-worktree-state/src/checkout/mod.rs` (104 lines)
- `gix/src/repository/checkout.rs` (14 lines)
- `gix/src/repository/worktree.rs` (145 lines)
- `gix/src/repository/index.rs` (180 lines)
- `gix-worktree-state/tests/state/checkout.rs` (712 lines of test examples)

---

## Current State (VERIFIED)

**File:** `src/checkout.rs` lines 35-62

```rust
pub fn checkout(repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let CheckoutOpts {
            reference,
            force: _,  // ❌ BUG: Force flag explicitly ignored!
        } = opts;

        // ✅ Step 1: Resolve reference (CORRECT)
        let gix_repo = repo.raw();
        let parsed = gix_repo.rev_parse(reference.as_bytes().as_bstr())?;
        let object_id = parsed.single().ok_or(...)?;

        // ❌ Step 2: MISSING - No worktree file update!
        // ❌ Current code only moves HEAD, doesn't touch working tree files

        // ✅ Step 3: Update HEAD (CORRECT, but should be LAST)
        gix_repo.reference("HEAD", object_id, ...)?;

        Ok(())
    })
}
```

**Problems:**
1. No worktree file checkout (critical missing functionality)
2. Force flag ignored (bug)
3. Operation order wrong (HEAD updated before files)
4. No bare repo detection

---

## Required Implementation (DEFINITIVE)

### API Analysis from Source Code

**From `gix-worktree-state/src/checkout/function.rs:17-28`:**

```rust
pub fn checkout<Find>(
    index: &mut gix_index::State,           // ← Need this
    dir: impl Into<std::path::PathBuf>,     // ← Worktree path
    objects: Find,                           // ← Object database
    files: &dyn gix_features::progress::Count,
    bytes: &dyn gix_features::progress::Count,
    should_interrupt: &AtomicBool,
    options: crate::checkout::Options,       // ← Configuration
) -> Result<crate::checkout::Outcome, crate::checkout::Error>
where
    Find: gix_object::Find + Send + Clone,
```

**From `gix/src/repository/index.rs:147-158`:**

```rust
impl Repository {
    pub fn index_from_tree(&self, tree: &gix_hash::oid)
        -> Result<gix_index::File, super::index_from_tree::Error>
    {
        Ok(gix_index::File::from_state(
            gix_index::State::from_tree(tree, self, self.config.protect_options()?).map_err(|err| {
                super::index_from_tree::Error::IndexFromTree {
                    id: tree.into(),
                    source: err,
                }
            })?,
            self.git_dir().join("index"),
        ))
    }
}
```

**From `gix/src/repository/checkout.rs:8-14`:**

```rust
impl Repository {
    pub fn checkout_options(
        &self,
        attributes_source: gix_worktree::stack::state::attributes::Source,
    ) -> Result<gix_worktree_state::checkout::Options, config::checkout_options::Error> {
        self.config.checkout_options(self, attributes_source)
    }
}
```

**From `gix/src/repository/worktree.rs:49-54`:**

```rust
impl Repository {
    pub fn worktree(&self) -> Option<Worktree<'_>> {
        self.workdir().map(|path| Worktree { parent: self, path })
    }
}
```

---

## Complete Implementation Steps

### Step 1: Get Commit Object

**Location:** After line 53 in `src/checkout.rs`

```rust
// Get the commit object (not just the oid)
let commit = gix_repo
    .find_object(object_id)
    .map_err(|e| GitError::Gix(e.into()))?
    .try_into_commit()
    .map_err(|_| GitError::InvalidInput(
        format!("Reference '{}' does not point to a commit", reference)
    ))?;
```

**Why:** The checkout operation needs the tree ID from the commit, not just the commit OID.

### Step 2: Extract Tree ID

```rust
// Get the tree from the commit
let tree_id = commit.tree_id()
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Why:** `gix_worktree_state::checkout` requires an index, which we build from the tree.

### Step 3: Create Index from Tree

**Based on `gix/src/repository/index.rs:147-158`:**

```rust
// Create an index from the tree (this is expensive but necessary)
let mut index = gix_repo
    .index_from_tree(&tree_id)
    .map_err(|e| GitError::Gix(e.into()))?;
```

**Why:** The checkout function operates on an index (flat structure), not a tree (hierarchical structure). This is a fundamental requirement from `gix-worktree-state/src/checkout/function.rs:17`.

### Step 4: Get Worktree (with Bare Repo Check)

**Based on `gix/src/repository/worktree.rs:49-54`:**

```rust
// Ensure this is not a bare repository
let worktree = gix_repo
    .worktree()
    .ok_or_else(|| GitError::InvalidInput(
        "Cannot checkout files in bare repository (no working directory)".to_string()
    ))?;

let worktree_path = worktree.base().to_owned();
```

**Why:** Bare repositories have no working tree. From `gix/src/repository/worktree.rs:49`, `worktree()` returns `None` for bare repos.

### Step 5: Configure Checkout Options

**Based on `gix/src/repository/checkout.rs:8-14` and test examples:**

```rust
// Get checkout options from repository configuration
let mut checkout_opts = gix_repo
    .checkout_options(gix_worktree::stack::state::attributes::Source::WorktreeThenIdMapping)
    .map_err(|e| GitError::Gix(e.into()))?;

// Apply force flag from user options
checkout_opts.overwrite_existing = force;  // ← FIX: Use the force flag!
checkout_opts.destination_is_initially_empty = false;
```

**Why:**
- `checkout_options()` reads git config for filters, CRLF handling, etc.
- `overwrite_existing` corresponds to `git checkout --force`
- `destination_is_initially_empty = false` because we're updating an existing worktree
- From test file line 99: `opts.overwrite_existing = true` demonstrates force checkout

### Step 6: Perform Worktree Checkout

**Based on `gix-worktree-state/src/checkout/function.rs:17-28` and tests:**

```rust
use std::sync::atomic::AtomicBool;

// Perform the actual checkout
let outcome = gix_worktree_state::checkout(
    &mut index,
    worktree_path,
    gix_repo.objects.clone().into_arc()
        .map_err(|e| GitError::Gix(e.into()))?,
    &gix::progress::Discard,      // File count progress
    &gix::progress::Discard,      // Bytes written progress
    &AtomicBool::new(false),      // Interrupt flag
    checkout_opts,
).map_err(|e| GitError::Gix(e.into()))?;
```

**Why:** This is the CORE missing functionality. From `gix-worktree-state/src/checkout/function.rs:9-13`:
> "Checkout the entire `index` into `dir`, and resolve objects found in index entries with `objects` to write their content to their respective path in `dir`."

### Step 7: Handle Errors and Collisions

**Based on test patterns and `gix-worktree-state/src/checkout/mod.rs:21-36`:**

```rust
// Check for checkout errors
if !outcome.errors.is_empty() {
    return Err(GitError::Gix(
        format!("Checkout encountered {} error(s)", outcome.errors.len()).into()
    ));
}

// Check for file collisions (case-insensitive filesystems)
if !outcome.collisions.is_empty() && !force {
    return Err(GitError::Gix(
        format!(
            "Checkout encountered {} collision(s) - use force to override",
            outcome.collisions.len()
        ).into()
    ));
}
```

**Why:**
- `outcome.errors` contains IO errors during checkout (from mod.rs:32-35)
- `outcome.collisions` tracks case-sensitivity conflicts (from mod.rs:29)
- Tests show collisions should be rejected unless force is enabled

### Step 8: Update HEAD (ONLY After Successful Checkout)

**This code ALREADY EXISTS at line 59-62, but must move to AFTER checkout:**

```rust
// NOW update HEAD (only after files are successfully checked out)
gix_repo.reference(
    "HEAD",
    object_id,
    gix::refs::transaction::PreviousValue::Any,
    format!("checkout: moving from HEAD to {}", reference),
).map_err(|e| GitError::Gix(e.into()))?;
```

**Why:** If file checkout fails, HEAD should NOT move. This is standard Git behavior.

---

## Required Import Additions

**At top of `src/checkout.rs`:**

```rust
use std::sync::atomic::AtomicBool;
```

**Already imported (can be moved to top):**
- `use gix::bstr::ByteSlice;` (currently inline at line 49)

---

## Complete Fixed Implementation

```rust
pub fn checkout(repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        let CheckoutOpts { reference, force } = opts;

        // Step 1: Resolve reference to object ID
        use gix::bstr::ByteSlice;
        let gix_repo = repo.raw();
        let parsed = gix_repo.rev_parse(reference.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // Step 2: Get commit object
        let commit = gix_repo
            .find_object(object_id)
            .map_err(|e| GitError::Gix(e.into()))?
            .try_into_commit()
            .map_err(|_| GitError::InvalidInput(
                format!("Reference '{}' does not point to a commit", reference)
            ))?;

        // Step 3: Extract tree ID from commit
        let tree_id = commit.tree_id()
            .map_err(|e| GitError::Gix(e.into()))?;

        // Step 4: Create index from tree
        let mut index = gix_repo
            .index_from_tree(&tree_id)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Step 5: Get worktree path (fail if bare repository)
        let worktree = gix_repo
            .worktree()
            .ok_or_else(|| GitError::InvalidInput(
                "Cannot checkout files in bare repository (no working directory)".to_string()
            ))?;
        let worktree_path = worktree.base().to_owned();

        // Step 6: Configure checkout options
        let mut checkout_opts = gix_repo
            .checkout_options(gix_worktree::stack::state::attributes::Source::WorktreeThenIdMapping)
            .map_err(|e| GitError::Gix(e.into()))?;
        checkout_opts.overwrite_existing = force;
        checkout_opts.destination_is_initially_empty = false;

        // Step 7: Perform the actual file checkout
        use std::sync::atomic::AtomicBool;
        let outcome = gix_worktree_state::checkout(
            &mut index,
            worktree_path,
            gix_repo.objects.clone().into_arc()
                .map_err(|e| GitError::Gix(e.into()))?,
            &gix::progress::Discard,
            &gix::progress::Discard,
            &AtomicBool::new(false),
            checkout_opts,
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Step 8: Handle errors and collisions
        if !outcome.errors.is_empty() {
            return Err(GitError::Gix(
                format!("Checkout encountered {} error(s)", outcome.errors.len()).into()
            ));
        }
        if !outcome.collisions.is_empty() && !force {
            return Err(GitError::Gix(
                format!(
                    "Checkout encountered {} collision(s) - use force to override",
                    outcome.collisions.len()
                ).into()
            ));
        }

        // Step 9: Update HEAD (ONLY after successful checkout)
        gix_repo.reference(
            "HEAD",
            object_id,
            gix::refs::transaction::PreviousValue::Any,
            format!("checkout: moving from HEAD to {}", reference),
        ).map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}
```

---

## Verification from Real Tests

**From `gix-worktree-state/tests/state/checkout.rs`:**

### Test: Overwriting Files Works (lines 171-238)
```rust
let mut opts = opts_from_probe();
opts.overwrite_existing = true;  // ← Force mode
opts.destination_is_initially_empty = false;  // ← Existing worktree

let outcome = checkout_index_in_tmp_dir_opts(opts.clone(), "make_mixed", None, ...)?;
assert!(outcome.collisions.is_empty());
```

**Confirms:**
- `overwrite_existing = true` for force checkout
- `destination_is_initially_empty = false` when updating existing worktree
- Collisions should be empty when force is enabled

### Test: Checkout Updates Files (lines 614-636)
```rust
fn checkout_index_in_tmp_dir_opts(...) -> Result<...> {
    let mut index = gix_index::File::at(...)?;
    let odb = gix_odb::at(git_dir.join("objects"))?.into_inner().into_arc()?;

    let outcome = gix_worktree_state::checkout(
        &mut index,
        destination.path(),
        db,
        &progress::Discard,
        &progress::Discard,
        &AtomicBool::default(),
        opts,
    )?;
    Ok((source_tree, destination, index, outcome))
}
```

**Confirms:**
- Index loaded from `.git/index`
- Object database converted to Arc
- Progress handlers can be Discard
- AtomicBool for interrupts

---

## Dependencies Already Present

**Verified in `Cargo.toml`:**
```toml
[dependencies]
gix = { version = "0.73", features = [
    "blocking-network-client",
    "max-performance",
    "credentials",
    "revision",
    "index",
    "blob-diff",
    "worktree-mutation",  # ← Required for checkout
] }
```

✅ All necessary features already enabled.

---

## Definition of Done

- [ ] Working directory files updated during checkout
- [ ] Force flag properly used (not ignored)
- [ ] Bare repositories return clear error
- [ ] Checkout errors handled properly
- [ ] File collisions handled (force can override)
- [ ] HEAD updated AFTER successful file checkout
- [ ] Misleading comments removed (lines 52-53)
- [ ] Import added: `use std::sync::atomic::AtomicBool;`

---

## Testing Strategy

### Manual Test

```rust
use gitgix::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = open_repo("/path/to/repo".into()).await??;

    // Test 1: Normal checkout
    checkout(repo.clone(), CheckoutOpts::new("main")).await??;

    // Test 2: Force checkout with local changes
    checkout(repo.clone(), CheckoutOpts::new("other-branch").force(true)).await??;

    // Test 3: Checkout specific commit
    checkout(repo, CheckoutOpts::new("abc123")).await??;

    Ok(())
}
```

### Expected Behavior

1. Files in working directory match checked-out commit
2. Force overwrites local modifications
3. Bare repo checkout fails with clear error
4. HEAD points to checked-out reference

---

## References

**Gitoxide Source Files Read:**
- `/tmp/gitoxide/gix-worktree-state/src/checkout/function.rs` (main checkout implementation)
- `/tmp/gitoxide/gix-worktree-state/src/checkout/mod.rs` (types and options)
- `/tmp/gitoxide/gix/src/repository/checkout.rs` (Repository::checkout_options)
- `/tmp/gitoxide/gix/src/repository/index.rs` (Repository::index_from_tree)
- `/tmp/gitoxide/gix/src/repository/worktree.rs` (Repository::worktree)
- `/tmp/gitoxide/gix-worktree-state/tests/state/checkout.rs` (comprehensive test examples)

**Total lines of source code read:** ~1,300 lines

All recommendations based on ACTUAL code, not conjecture.
