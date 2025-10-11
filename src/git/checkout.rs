//! Git checkout operation with comprehensive options.
//!
//! This module provides the `CheckoutOpts` builder pattern and checkout operation
//! implementation for the GitGix service.

use std::sync::atomic::AtomicBool;

use gix::bstr::ByteSlice;
use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use gix::refs::Target;

use crate::runtime::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `checkout` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct CheckoutOpts {
    pub reference: String,
    pub force: bool,
}

impl CheckoutOpts {
    /// Create new checkout options for the given reference.
    #[inline]
    pub fn new<S: Into<String>>(reference: S) -> Self {
        Self {
            reference: reference.into(),
            force: false,
        }
    }

    /// Enable force checkout (overwrite local changes).
    #[inline]
    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }
}

/// Execute checkout operation with the given options.
///
/// This performs a complete Git checkout operation:
/// 1. Resolves the reference to a commit
/// 2. Extracts the tree from the commit
/// 3. Updates the working directory files
/// 4. Updates the index
/// 5. Updates HEAD (symbolic for branches, direct for commits/tags)
///
/// # Symbolic vs Detached HEAD
///
/// - Local branches (e.g., "main", "refs/heads/feature") → Symbolic HEAD
/// - Remote branches (e.g., "origin/main") → Detached HEAD
/// - Tags (e.g., "v1.0", "refs/tags/v1.0") → Detached HEAD
/// - Commit SHAs (e.g., "abc123") → Detached HEAD
pub fn checkout(repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let CheckoutOpts { reference, force } = opts;

        // Step 1: Resolve reference to object ID
        let parsed = repo
            .rev_parse(reference.as_bytes().as_bstr())
            .map_err(|e| {
                GitError::InvalidInput(format!(
                    "Failed to resolve reference '{}': {}",
                    reference, e
                ))
            })?;

        let object_id = parsed.single().ok_or_else(|| {
            GitError::InvalidInput(format!(
                "Reference '{}' is ambiguous (matches multiple objects)",
                reference
            ))
        })?;

        // Step 2: Get commit object
        let commit = repo
            .find_object(object_id)
            .map_err(|e| {
                GitError::InvalidInput(format!("Failed to find object for '{}': {}", reference, e))
            })?
            .try_into_commit()
            .map_err(|_| {
                GitError::InvalidInput(format!(
                    "Reference '{}' (oid: {}) does not point to a commit",
                    reference, object_id
                ))
            })?;

        // Step 3: Extract tree ID from commit
        let tree_id = commit.tree_id().map_err(|e| {
            GitError::InvalidInput(format!(
                "Failed to get tree from commit {}: {}",
                object_id, e
            ))
        })?;

        // Step 4: Create index from tree
        let mut index = repo.index_from_tree(&tree_id).map_err(|e| {
            GitError::Gix(format!("Failed to create index from tree {}: {}", tree_id, e).into())
        })?;

        // Step 5: Get worktree path (fail if bare repository)
        let worktree = repo.worktree().ok_or_else(|| {
            GitError::InvalidInput(
                "Cannot checkout in bare repository (no working directory)".to_string(),
            )
        })?;
        let worktree_path = worktree.base().to_owned();

        // Step 6: Configure checkout options
        let mut checkout_opts = repo
            .checkout_options(
                gix::worktree::stack::state::attributes::Source::WorktreeThenIdMapping,
            )
            .map_err(|e| {
                GitError::Gix(format!("Failed to create checkout options: {}", e).into())
            })?;
        checkout_opts.overwrite_existing = force;
        checkout_opts.destination_is_initially_empty = false;

        // Step 7: Perform the actual file checkout
        let outcome = gix::worktree::state::checkout(
            &mut index,
            worktree_path.clone(),
            repo.objects.clone().into_arc().map_err(|e| {
                GitError::Gix(format!("Failed to access object database: {}", e).into())
            })?,
            &gix::progress::Discard,
            &gix::progress::Discard,
            &AtomicBool::new(false),
            checkout_opts,
        )
        .map_err(|e| GitError::Gix(format!("Checkout operation failed: {}", e).into()))?;

        // Step 8: Handle errors and collisions
        if !outcome.errors.is_empty() {
            let first_error = &outcome.errors[0];
            return Err(GitError::Gix(
                format!(
                    "Checkout failed with {} error(s). First error: {}. Working directory may be in a partial state.",
                    outcome.errors.len(),
                    first_error.error
                )
                .into(),
            ));
        }

        if !outcome.collisions.is_empty() && !force {
            // Collect collision details for helpful error message
            let collision_paths: Vec<String> = outcome
                .collisions
                .iter()
                .take(10) // Show first 10 to avoid overwhelming output
                .map(|entry| {
                    std::str::from_utf8(entry.path.as_ref())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|_| format!("{:?}", entry.path))
                })
                .collect();

            let collision_summary = if outcome.collisions.len() > 10 {
                format!("{} (showing first 10)", collision_paths.join(", "))
            } else {
                collision_paths.join(", ")
            };

            return Err(GitError::Gix(
                format!(
                    "Checkout blocked: {} file collision(s) detected. Files: {}. Use force=true to overwrite.",
                    outcome.collisions.len(),
                    collision_summary
                )
                .into(),
            ));
        }

        // Step 9: Write updated index to disk
        let index_path = repo.index_path();
        let mut file = std::fs::File::create(&index_path).map_err(|e| {
            GitError::Io(std::io::Error::new(
                e.kind(),
                format!(
                    "Failed to create index file at {}: {}",
                    index_path.display(),
                    e
                ),
            ))
        })?;

        use gix::index::write::Options;
        index.write_to(&mut file, Options::default()).map_err(|e| {
            GitError::Gix(
                format!("Failed to write index to {}: {}", index_path.display(), e).into(),
            )
        })?;

        // Step 10: Update HEAD (symbolic for local branches, direct otherwise)
        // Determine if this is a local branch that should use symbolic HEAD
        let is_local_branch = if reference.starts_with("refs/heads/") {
            // Already fully qualified - check if it exists
            repo.try_find_reference(reference.as_bytes().as_bstr())
                .map_err(|e| GitError::Gix(format!("Failed to check reference: {}", e).into()))?
                .is_some()
        } else if !reference.starts_with("refs/") && !reference.contains('/') {
            // Short name without path separator - might be local branch
            // Check refs/heads/{reference}
            let full_ref_name = format!("refs/heads/{}", reference);
            repo.try_find_reference(full_ref_name.as_bytes().as_bstr())
                .map_err(|e| GitError::Gix(format!("Failed to check reference: {}", e).into()))?
                .is_some()
        } else {
            // Other patterns (origin/main, tags/v1.0, commit SHA) → detached HEAD
            false
        };

        if is_local_branch {
            // Symbolic HEAD update: HEAD → refs/heads/branch
            let full_ref_name = if reference.starts_with("refs/heads/") {
                reference.clone()
            } else {
                format!("refs/heads/{}", reference)
            };

            // Create symbolic reference using edit_reference
            let sym_target: gix::refs::FullName =
                full_ref_name.as_str().try_into().map_err(|e| {
                    GitError::InvalidInput(format!(
                        "Invalid reference name '{}': {}",
                        full_ref_name, e
                    ))
                })?;

            repo.edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        mode: RefLog::AndReference,
                        force_create_reflog: false,
                        message: format!("checkout: moving from HEAD to {}", reference).into(),
                    },
                    expected: PreviousValue::Any,
                    new: Target::Symbolic(sym_target),
                },
                name: "HEAD".try_into().map_err(|e| {
                    GitError::InvalidInput(format!("Invalid HEAD reference: {}", e))
                })?,
                deref: false,
            })
            .map_err(|e| {
                GitError::Gix(
                    format!("Failed to update HEAD to branch '{}': {}", full_ref_name, e).into(),
                )
            })?;
        } else {
            // Direct HEAD update: HEAD → commit (detached HEAD)
            repo.reference(
                "HEAD",
                object_id,
                PreviousValue::Any,
                format!("checkout: moving from HEAD to {}", reference),
            )
            .map_err(|e| {
                GitError::Gix(
                    format!("Failed to update HEAD to commit {}: {}", object_id, e).into(),
                )
            })?;
        }

        Ok(())
    })
}
