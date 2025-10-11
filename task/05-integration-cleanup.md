# Task 05: Integration & Cleanup

## Objective
Integrate the new runtime into lib.rs, update all operation modules, and remove obsolete files.

## Phase 1: lib.rs Integration

### 1. Add runtime module declaration

**Location:** `src/lib.rs` (after other modules)

```rust
// Runtime implementation
pub mod runtime;
```

### 2. Re-export runtime types

```rust
pub use runtime::GitGixRuntime;
```

### 3. Update existing free functions to delegate

**Pattern for all operations:**
```rust
// Keep backward-compatible API
pub fn clone_repo(opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
    GitGixRuntime::default().clone_repo(opts)
}

pub fn open_repo(path: PathBuf) -> AsyncTask<GitResult<RepoHandle>> {
    GitGixRuntime::default().open_repo(path)
}

pub fn fetch(repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
    GitGixRuntime::default().fetch(repo, opts)
}

// ... repeat for all 9 operations
```

### 4. Keep or Remove Individual Modules?

**Decision:** REMOVE individual operation modules once runtime.rs is complete.

**Rationale:**
- runtime.rs contains all implementations
- Individual modules are now redundant
- Reduces code duplication
- Cleaner architecture

**Files to remove:**
- `src/add.rs`
- `src/branch.rs`
- `src/checkout.rs`
- `src/clone.rs`
- `src/commit.rs`
- `src/fetch.rs`
- `src/log.rs`
- `src/merge.rs`
- `src/open.rs`

**Update lib.rs:**
```rust
// Remove these lines:
// pub mod add;
// pub mod branch;
// ... etc

// Keep only:
pub mod async_task;
pub mod runtime;

// Re-exports stay the same:
pub use runtime::GitGixRuntime;
```

## Phase 2: Remove Obsolete Draft Files

### Delete immediately:
```bash
rm src/a.rs
rm src/b.rs
rm src/c.rs
rm src/d.rs
```

**Rationale:**
- a.rs → traits/types merged into lib.rs
- b.rs → implementation merged into runtime.rs  
- c.rs → inferior alternate, not needed
- d.rs → duplicate of b.rs, not needed

## Phase 3: Update Examples

**Files to update:** All files in `examples/`

**Pattern:**
```rust
// OLD (if they used individual modules):
use gitgix::clone::clone_repo;

// NEW:
use gitgix::clone_repo;  // Now from lib.rs delegation
```

**Or use trait-based:**
```rust
use gitgix::{GitGixRuntime, GitGixService};

fn main() {
    let runtime = GitGixRuntime::new();
    let task = runtime.clone_repo(opts);
    // ...
}
```

## Phase 4: Documentation Updates

### 1. Update README.md

Add section on trait-based usage:
```markdown
## Usage

### Simple API (free functions)
```rust
use gitgix::*;

let task = clone_repo(CloneOpts::new("url", "/path"));
```

### Trait-based API (testable)
```rust
use gitgix::{GitGixRuntime, GitGixService};

let runtime = GitGixRuntime::new();
let task = runtime.clone_repo(CloneOpts::new("url", "/path"));
```
```

### 2. Update module-level docs

**File:** `src/lib.rs` (top comment)

Update to mention:
- Arc-based zero-copy repository handles
- Trait-based service architecture
- True streaming for unbounded operations
- Zero unwrap/expect guarantee

### 3. Add rustdoc examples

Add doc tests to key types showing both usage patterns.

## Phase 5: Cargo.toml Updates

Ensure all dependencies are present:
```toml
[dependencies]
gix = "0.74"
tokio = { version = "1", features = ["sync", "rt-multi-thread", "macros"] }
futures = "0.3"
chrono = "0.4"
thiserror = "2.0"
derive_more = { version = "1", features = ["display", "from"] }

[dev-dependencies]
tokio = { version = "1", features = ["full"] }
tempfile = "3"
```

## Validation Checklist

### Code Quality
- ✅ `cargo check` passes
- ✅ `cargo clippy -- -D warnings` passes
- ✅ `cargo test` all tests pass
- ✅ `cargo doc` generates without warnings
- ✅ No dead code warnings

### File Structure
- ✅ `src/runtime.rs` exists with full implementation
- ✅ `src/a.rs` deleted
- ✅ `src/b.rs` deleted
- ✅ `src/c.rs` deleted
- ✅ `src/d.rs` deleted
- ✅ Individual operation modules deleted (add.rs, branch.rs, etc.)
- ✅ lib.rs properly exports everything

### API Compatibility
- ✅ Existing examples still work
- ✅ Free functions still available
- ✅ New trait-based API available
- ✅ No breaking changes for current users

### Documentation
- ✅ README.md updated
- ✅ Module docs updated
- ✅ Examples show both usage patterns
- ✅ Rustdoc builds cleanly

## Migration Guide for Users

Create `MIGRATION.md`:

```markdown
# Migration Guide

## No Breaking Changes

The new version maintains 100% backward compatibility. Your existing code continues to work.

## New Capabilities

### 1. Trait-Based Testing

You can now mock Git operations:

```rust
impl GitGixService for MockGit {
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
        // Return test data
    }
}
```

### 2. Performance Improvements

Repository handles now use Arc internally. Cloning a handle is zero-cost.

Before: Each operation reopened the repository  
After: Repository opened once, shared via Arc

**Expected speedup:** 10-100× for multi-operation workflows


### 3. True Streaming

Log operations now stream results through channels instead of collecting in Vec.

Before: Loads entire history into memory  
After: Processes commits one at a time
```

## Dependencies
- Task 01 complete
- Task 02 complete
- Task 03 complete
- Task 04 complete

## Estimated Complexity
**Medium** - Mechanical changes but touches many files.

## Rollback Plan

If issues found after integration:

1. Git branch `backup-old-impl` before deleting files
2. Keep old modules temporarily with `_old` suffix
3. Run parallel testing before full deletion
4. Gradual rollout: lib.rs delegates to new, but keep old code for 1 release

## Completion Criteria

✅ All obsolete files deleted  
✅ lib.rs properly integrated  
✅ All tests pass  
✅ Documentation updated  
✅ Examples verified working  
✅ No clippy warnings  
✅ Performance benchmarks show improvement  
✅ Zero regression in functionality  
