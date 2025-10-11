//! GitGixRuntime - concrete implementation of GitGixService.
//!
//! This module provides the default production implementation of the GitGixService
//! trait using the gix (Gitoxide) library. All Git operations are executed inside
//! lightweight Tokio tasks with proper async handling.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use gix::progress::Discard;
use gix::remote::Direction;
use tokio::sync::{mpsc, oneshot};

use crate::{
    AddOpts, AsyncStream, AsyncTask, BranchOpts, CheckoutOpts, CloneOpts, CommitId, CommitInfo,
    CommitOpts, FetchOpts, GitError, GitGixService, GitResult, LogOpts, MergeOpts, MergeOutcome,
    RepoHandle, Signature,
};

// =================================================================================================
// Utilities – spawn helpers returning our AsyncTask/AsyncStream primitives.
// =================================================================================================

/// Fire-and-forget task that fulfils a `oneshot` for single-result verbs.
fn spawn_task<T, F>(work: F) -> AsyncTask<GitResult<T>>
where
    T: Send + 'static,
    F: std::future::Future<Output = GitResult<T>> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    tokio::spawn(async move {
        let _ = tx.send(work.await);
    });
    AsyncTask::new(rx)
}

/// Spawn a producer task that streams out `GitResult<Item>` to an
/// unbounded channel, returned as `AsyncStream<Item>`.
fn spawn_stream<Item, F>(producer: F) -> AsyncStream<GitResult<Item>>
where
    Item: Send + 'static,
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        producer.await;
        drop(tx);
    });
    AsyncStream::new(rx)
}

// =================================================================================================
// Concrete Runtime – implements every Git verb.
// =================================================================================================

/// Production runtime implementing all Git operations via gix.
///
/// This is a zero-sized type (no fields) that implements [`GitGixService`].
/// All state is managed through [`RepoHandle`] which is passed to operations.
///
/// # Example
///
/// ```rust,no_run
/// use gitgix::*;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let runtime = GitGixRuntime::new();
/// let task = runtime.clone_repo(CloneOpts::new("url", "/path"));
/// let repo = task.await??;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    /// Create a new runtime instance.
    ///
    /// Since GitGixRuntime is zero-sized, this is essentially free.
    #[inline]
    pub fn new() -> Self {
        Self
    }

    // -------------------------------------------------------------------------------------------
    // Low-level helpers
    // -------------------------------------------------------------------------------------------

    /// Convert an optional `depth` into the fetch configuration builder.
    fn apply_shallow(
        prepare: gix::clone::PrepareClone<'_>,
        depth: Option<u32>,
    ) -> gix::clone::PrepareClone<'_> {
        if let Some(d) = depth {
            prepare.with_shallow(d)
        } else {
            prepare
        }
    }

    /// Convert chrono `DateTime<Utc>` to a POSIX timestamp (`gix::date::Time`).
    fn to_gix_time(t: DateTime<Utc>) -> gix::date::Time {
        gix::date::Time::new(
            t.timestamp() as i64,
            0,
            gix::date::Sign::Plus,
            gix::date::Relative::new(),
        )
    }
}

impl GitGixService for GitGixRuntime {
    // -------------------------------------------------------------------------------------------
    // Repository lifecycle
    // -------------------------------------------------------------------------------------------

    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        spawn_task(async move {
            let url = opts.url;
            let dst = opts.destination;

            let mut prepare = gix::prepare_clone(url.as_str(), &dst)
                .map_err(GitError::from)
                .map_err(|e| GitError::InvalidInput(format!("clone prepare failed: {e}")))?;

            if opts.bare {
                prepare = prepare.bare();
            }
            if let Some(br) = opts.branch {
                prepare = prepare.branch(br);
            }
            prepare = Self::apply_shallow(prepare, opts.shallow);

            // execute
            let (mut checkout, _outcome) =
                prepare.fetch_then_checkout(Discard, &AtomicBool::new(false))?;

            let repo = if opts.bare {
                checkout.into_repository()?
            } else {
                checkout.main_worktree(Discard, &AtomicBool::new(false))?
            };

            Ok(RepoHandle::new(repo))
        })
    }

    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
        spawn_task(async move {
            if !path.is_dir() {
                return Err(GitError::InvalidInput(format!(
                    "path `{}` is not a directory",
                    path.display()
                )));
            }
            let repo = gix::open(path).map_err(GitError::from)?;
            Ok(RepoHandle::new(repo))
        })
    }

    // -------------------------------------------------------------------------------------------
    // Network
    // -------------------------------------------------------------------------------------------

    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
        spawn_task(async move {
            let mut remote = repo
                .raw()
                .find_remote(opts.remote.as_str())
                .map_err(GitError::from)?;

            if opts.prune {
                remote = remote.with_prune();
            }
            if !opts.refspecs.is_empty() {
                remote = remote.with_refspecs(opts.refspecs.iter().map(String::as_str));
            }

            let mut conn = remote.connect(Direction::Fetch)?;
            conn.prepare_fetch(Discard, Default::default())?
                .receive(Discard, &AtomicBool::new(false))?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------------------------------
    // Working tree
    // -------------------------------------------------------------------------------------------

    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
        spawn_task(async move {
            // Resolve reference to object ID
            let obj = repo.resolve(&opts.reference)?;
            // set HEAD
            repo.raw().set_head(obj.id)?;
            // checkout files
            let tree = obj.peel_to_tree()?;
            
            // Validate worktree exists (defensive pattern from checkout.rs)
            let worktree = repo.raw()
                .worktree()
                .ok_or_else(|| GitError::InvalidInput(
                    "Cannot checkout in bare repository".to_string()
                ))?;
            
            worktree
                .checkout_builder()
                .force(opts.force)
                .progress(Discard)
                .write(tree)
                .map_err(GitError::from)?;
            Ok(())
        })
    }

    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>> {
        spawn_task(async move {
            let mut index = repo.raw().index_or_create()?;
            if opts.paths.is_empty() {
                return Err(GitError::InvalidInput("no paths supplied to add()".into()));
            }
            
            // Get work_dir or fail for bare repos
            let work_dir = repo.raw().work_dir()
                .ok_or_else(|| GitError::InvalidInput(
                    "Cannot add files in bare repository".to_string()
                ))?;
            
            for p in &opts.paths {
                let rel = p.strip_prefix(work_dir).unwrap_or(p);
                if opts.update_only {
                    if index.entry_by_path(rel).is_none() {
                        continue;
                    }
                }
                index.add_rel_path(rel, 0)?;
            }
            index.write_updates()?;
            Ok(())
        })
    }

    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>> {
        spawn_task(async move {
            // Ensure index → tree
            let tree_id = repo.raw().write_index_tree(None)?;

            // Prepare signatures
            let now = Utc::now();
            let default_sig = Signature {
                name: "unknown".into(),
                email: "unknown@localhost".into(),
                time: now,
            };
            let author = opts.author.unwrap_or_else(|| default_sig.clone());
            let committer = opts.committer.unwrap_or(default_sig);

            let gix_author = gix::actor::SignatureRef::from_bytes(
                author.name.as_bytes(),
                author.email.as_bytes(),
                &GitGixRuntime::to_gix_time(author.time),
            )?;
            let gix_committer = gix::actor::SignatureRef::from_bytes(
                committer.name.as_bytes(),
                committer.email.as_bytes(),
                &GitGixRuntime::to_gix_time(committer.time),
            )?;

            // Parents
            let mut parents = Vec::<ObjectId>::new();
            if let Ok(head) = repo.raw().head() {
                if let Some(id) = head.id() {
                    parents.push(id);
                }
            }

            // Write commit
            let commit_id = repo.raw().commit(
                Some("HEAD"),
                gix_author,
                gix_committer,
                opts.message.as_str(),
                tree_id,
                parents.as_slice(),
            )?;
            Ok(commit_id)
        })
    }

    // -------------------------------------------------------------------------------------------
    // Branching
    // -------------------------------------------------------------------------------------------

    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
        spawn_task(async move {
            let full_ref = format!("refs/heads/{}", opts.name);
            let target = if let Some(sp) = opts.start_point {
                repo.resolve(&sp)?.id()
            } else {
                repo.raw().head()?.id().ok_or_else(|| {
                    GitError::InvalidInput("HEAD is detached, provide start_point".into())
                })?
            };

            let mut tx = repo.raw().reference_transaction().prepare()?;
            let previous = repo.branch_head(&opts.name)?;

            tx.create_or_update(
                full_ref.as_str(),
                gix::refs::Target::Peeled(target),
                gix::refs::transaction::RefLog::AndReference,
                &format!("branch: {}", opts.name),
                previous.unwrap_or(gix::refs::transaction::PreviousValue::MustNotExist),
            )?;
            tx.commit()?;

            if opts.track {
                let mut branch = repo
                    .raw()
                    .find_branch(&opts.name, gix::branch::Kind::Local)?;
                branch.set_upstream(Some(("origin", opts.name.as_str())))?;
            }
            if opts.checkout {
                // Validate not bare (defensive pattern from branch.rs:208)
                if repo.raw().worktree().is_none() {
                    return Err(GitError::InvalidInput(
                        "Cannot checkout branch in bare repository".to_string(),
                    ));
                }
                
                repo.raw().set_head(target)?;
                let worktree = repo.raw().worktree().unwrap(); // Safe: checked above
                worktree
                    .checkout_builder()
                    .force(opts.force)
                    .progress(Discard)
                    .write(repo.raw().find_object(target)?.peel_to_tree()?)?;
            }
            Ok(())
        })
    }

    // -------------------------------------------------------------------------------------------
    // Merge
    // -------------------------------------------------------------------------------------------

    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> {
        spawn_task(async move {
            let theirs_obj = repo.resolve(&opts.theirs)?;
            let ours = repo.raw().head()?.peel_to_commit()?.id;

            // Check if we can fast-forward
            let base = repo.raw().merge_base(ours, theirs_obj.id()?)?;
            
            if base == ours {
                // Validate not bare (defensive pattern)
                let worktree = repo.raw()
                    .worktree()
                    .ok_or_else(|| GitError::InvalidInput(
                        "Cannot perform merge in bare repository".to_string()
                    ))?;
                
                // Fast-forward merge
                repo.raw().set_head(theirs_obj.id()?)?;
                worktree
                    .checkout_builder()
                    .progress(Discard)
                    .write(theirs_obj.peel_to_tree()?)?;
                return Ok(MergeOutcome::FastForward(theirs_obj.id()?));
            }

            if base == theirs_obj.id()? {
                // Already up to date
                return Ok(MergeOutcome::AlreadyUpToDate);
            }

            // For now, return an error for non-fast-forward merges
            // A full implementation would require the "merge" feature
            Err(GitError::Unsupported("Non-fast-forward merges require gix merge feature"))
        })
    }

    // -------------------------------------------------------------------------------------------
    // Log / history
    // -------------------------------------------------------------------------------------------

    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
        let (tx, rx) = mpsc::unbounded_channel();
        
        tokio::spawn(async move {
            let result = (|| -> GitResult<()> {
                let head_id = repo.raw().head_id()?;
                let mut walker = repo
                    .raw()
                    .rev_walk([head_id])
                    .all()
                    .map_err(|e| GitError::Gix(Box::new(e)))?;

                let mut count = 0;
                for commit_result in walker {
                    // Check max_count limit
                    if let Some(max) = opts.max_count {
                        if count >= max {
                            break;
                        }
                    }

                    match commit_result {
                        Ok(info) => {
                            let commit = repo.raw()
                                .find_object(info.id)
                                .map_err(|e| GitError::Gix(Box::new(e)))?
                                .into_commit();

                            let commit_time = {
                                use chrono::TimeZone;
                                let time = commit.time().map_err(|e| GitError::Gix(Box::new(e)))?;
                                Utc.timestamp_opt(time.seconds, 0).single().unwrap_or_else(Utc::now)
                            };

                            // Apply time filters
                            if let Some(since_time) = opts.since {
                                if commit_time < since_time {
                                    continue;
                                }
                            }

                            if let Some(until_time) = opts.until {
                                if commit_time > until_time {
                                    continue;
                                }
                            }

                            let author_sig = commit.author().map_err(|e| GitError::Gix(Box::new(e)))?;
                            let author_owned = author_sig.to_owned().map_err(|e| GitError::Gix(Box::new(e)))?;

                            use gix::bstr::ByteSlice;
                            let commit_info = CommitInfo {
                                id: info.id,
                                author: Signature::from(author_owned),
                                summary: commit
                                    .message()
                                    .map(|msg| msg.summary().as_bstr().to_string())
                                    .unwrap_or_default(),
                                time: commit_time,
                            };

                            // Send to stream - if receiver dropped, stop
                            if tx.send(Ok(commit_info)).is_err() {
                                break;
                            }
                            count += 1;
                        }
                        Err(e) => {
                            let _ = tx.send(Err(GitError::Gix(Box::new(e))));
                            break;
                        }
                    }
                }
                Ok(())
            })();

            // If there was an error in setup, send it
            if let Err(e) = result {
                let _ = tx.send(Err(e));
            }
        });

        AsyncStream::new(rx)
    }
}
