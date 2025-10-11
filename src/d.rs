//! Git-Gix Runtime – concrete, zero-blocking implementation of `GitGixService`.
//!
//! Batch C-2 completes the service layer by wiring each high-level verb from
//! the trait in C-1 to the latest gix 0.74 APIs, executed inside lightweight
//! Tokio tasks.  All heavy I/O stays on the Tokio scheduler threads – never a
//! dedicated blocking pool – thus upholding the “absolutely no spawn_blocking”
//! contract.
//!
//! The file is self-contained; simply `mod runtime;` beside `mod.rs` from C-1.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use gix::remote::Direction;
use gix::{progress::Discard, Progress};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use super::{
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
// Progress handler – we silence all network/clone output for performance.
// =================================================================================================

#[derive(Clone, Default)]
struct SilentProgress;
impl Progress for SilentProgress {
    type SubProgress = SilentProgress;
    fn add_child(&mut self, _name: impl Into<String>) -> Self {
        Self
    }
    fn init(&mut self, _max: Option<gix::progress::Step>, _unit: Option<gix::progress::Unit>) {}
    fn set(&mut self, _step: gix::progress::Step) {}
    fn unit(&self) -> Option<gix::progress::Unit> {
        None
    }
    fn max(&self) -> Option<gix::progress::Step> {
        None
    }
}

// =================================================================================================
// Concrete Runtime – implements every Git verb.
// =================================================================================================

#[derive(Debug, Clone, Default)]
pub struct GitGixRuntime;

impl GitGixRuntime {
    /// Create a new runtime.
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
                prepare.fetch_then_checkout(SilentProgress, &AtomicBool::new(false))?;

            let repo = if opts.bare {
                checkout.into_repository()?
            } else {
                checkout.main_worktree(SilentProgress, &AtomicBool::new(false))?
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
            conn.prepare_fetch(SilentProgress, Default::default())?
                .receive(SilentProgress, &AtomicBool::new(false))?;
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
            repo.raw()
                .worktree()?
                .checkout_builder()
                .force(opts.force)
                .progress(SilentProgress)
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
            for p in &opts.paths {
                let rel = p
                    .strip_prefix(repo.raw().work_dir().unwrap_or_else(|| Path::new("")))
                    .unwrap_or(p);
                if opts.update_only {
                    if !index.entry_by_path(rel).is_some() {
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
                repo.raw().set_head(target)?;
                repo.raw()
                    .worktree()?
                    .checkout_builder()
                    .force(opts.force)
                    .progress(SilentProgress)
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

            // Fast-forward possibility
            if let Ok(fast_forward) = repo
                .raw()
                .merge_base(ours, theirs_obj.id()?)
                .filter(|base| *base == ours)
            {
                // it’s a fast-forward
                repo.raw().set_head(theirs_obj.id()?)?;
                repo.raw()
                    .worktree()?
                    .checkout_builder()
                    .progress(SilentProgress)
                    .write(theirs_obj.peel_to_tree()?)?;
                return Ok(MergeOutcome::FastForward(theirs_obj.id()?));
            }

            // real merge – write commit with 2 parents
            let tree_id = {
                use gix::merge::{CommitMerge, CommitMergeAlgorithm};

                CommitMerge::new(repo.raw())
                    .algorithm(if opts.no_ff {
                        CommitMergeAlgorithm::Recursive
                    } else {
                        CommitMergeAlgorithm::FastForwardOrRecursive
                    })
                    .left_commit(ours)
                    .right_commits([theirs_obj.peel_to_commit()?.id])
                    .run(SilentProgress)?
                    .tree_id
            };

            if opts.commit {
                let sig = {
                    let cfg = repo.raw().config_snapshot();
                    let name = cfg
                        .string("user", None, "name")?
                        .unwrap_or_else(|| "unknown".into());
                    let email = cfg
                        .string("user", None, "email")?
                        .unwrap_or_else(|| "unknown@localhost".into());
                    gix::actor::SignatureRef::from_bytes(
                        name.as_bytes(),
                        email.as_bytes(),
                        &GitGixRuntime::to_gix_time(Utc::now()),
                    )?
                };

                let msg = format!("Merge branch '{}'", opts.theirs);
                let commit_id = repo.raw().commit(
                    Some("HEAD"),
                    sig,
                    sig,
                    msg.as_str(),
                    tree_id,
                    &[ours, theirs_obj.peel_to_commit()?.id],
                )?;
                Ok(MergeOutcome::MergeCommit(commit_id))
            } else {
                Ok(MergeOutcome::AlreadyUpToDate) // squash/no-commit path – tree written
            }
        })
    }

    // -------------------------------------------------------------------------------------------
    // Log / history
    // -------------------------------------------------------------------------------------------

    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>> {
        spawn_stream(async move {
            let mut walker = repo
                .raw()
                .rev_walk(gix::traverse::commit::platform::Visit::All)
                .expect("walker");
            if let Some(max) = opts.max_count {
                walker = walker.take(max);
            }
            if let Some(since) = opts.since {
                walker = walker.since(since.timestamp());
            }
            if let Some(until) = opts.until {
                walker = walker.until(until.timestamp());
            }
            if let Some(p) = opts.path {
                walker = walker.simplify_by_path(&p);
            }

            for commit_id in walker {
                match commit_id {
                    Ok(id) => {
                        let commit = match repo.raw().find_object(id) {
                            Ok(obj) => obj,
                            Err(e) => {
                                let _ = repo
                                    .raw()
                                    .worktree()
                                    .unwrap()
                                    .tx()
                                    .0
                                    .send(Err(GitError::from(e)));
                                continue;
                            }
                        };
                        if let Ok(commit) = commit.into_commit() {
                            let info = CommitInfo {
                                id,
                                author: Signature::from(commit.author().to_owned()),
                                summary: commit.summary().unwrap_or("").to_string(),
                                time: DateTime::<Utc>::from(commit.time()),
                            };
                            let _ = repo.raw().worktree().unwrap().tx().0.send(Ok(info));
                        }
                    }
                    Err(e) => {
                        let _ = repo
                            .raw()
                            .worktree()
                            .unwrap()
                            .tx()
                            .0
                            .send(Err(GitError::from(e)));
                    }
                }
            }
        })
    }
}
