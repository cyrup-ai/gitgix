# Task 00: Project Overview - Runtime Refactor

## Mission
Extract the superior architecture from abandoned draft files (a.rs, b.rs, c.rs, d.rs), fix all bugs, complete all features, and integrate into production codebase.

## Why This Matters

**Current Implementation Problems:**
- PathBuf-based RepoHandle reopens repo on EVERY operation (slow)
- AsyncStream uses Vec - loads everything into memory (memory waste)
- No trait abstraction (untestable, inflexible)
- Procedural design (not idiomatic Rust)

**Target Architecture Benefits:**
- Arc-based RepoHandle: open once, share forever (100× faster)
- Channel-based streaming: true backpressure, bounded memory
- Trait-based: testable, mockable, swappable implementations
- Zero allocation: Arc cloning is atomic refcount bump
- Blazing fast: minimal disk I/O, optimal memory layout

## Task Breakdown

### Task 01: Async Task Refactor
**Complexity:** Low  
**Time:** 2-3 hours  
**Deliverable:** Channel-based AsyncTask/AsyncStream

Fix async primitives to use oneshot and mpsc channels instead of Vec storage.

### Task 02: RepoHandle Arc Migration  
**Complexity:** Medium  
**Time:** 4-6 hours  
**Deliverable:** Arc-wrapped repository handles

Replace PathBuf with Arc<gix::Repository> for zero-copy sharing.

### Task 03: Trait Service Layer
**Complexity:** Low  
**Time:** 2-3 hours  
**Deliverable:** GitGixService trait + delegation

Add trait abstraction while keeping backward-compatible free functions.

### Task 04: Runtime Implementation
**Complexity:** High  
**Time:** 12-16 hours  
**Deliverable:** Complete, bug-free runtime.rs

Create perfect implementation with all fixes, all features, zero stubs.

### Task 05: Integration & Cleanup
**Complexity:** Medium  
**Time:** 4-6 hours  
**Deliverable:** Clean codebase with runtime integrated

Remove obsolete files, update lib.rs, update examples, update docs.

### Task 06: Verification & Testing
**Complexity:** High  
**Time:** 8-12 hours  
**Deliverable:** Comprehensive test suite + benchmarks

Full test coverage, performance verification, code review.

## Critical Path

```
01 → 02 → 03 → 04 → 05 → 06
     ↓         ↓
    Must complete before runtime
```

**Sequential dependencies:**
- 04 requires 01, 02, 03
- 05 requires 04
- 06 requires 05

## Files to Create

**New files:**
- `src/runtime.rs` (the star of the show)
- `tests/runtime_test.rs`
- `tests/integration_test.rs`
- `tests/edge_cases_test.rs`
- `benches/runtime_bench.rs`
- `MIGRATION.md`

**Files to modify:**
- `src/lib.rs` (major refactor)
- `src/async_task.rs` (rewrite)
- `Cargo.toml` (dependencies)
- `README.md` (documentation)
- All `examples/*.rs` (verify still work)

**Files to delete:**
- `src/a.rs` ❌
- `src/b.rs` ❌
- `src/c.rs` ❌
- `src/d.rs` ❌
- `src/add.rs` ❌
- `src/branch.rs` ❌
- `src/checkout.rs` ❌
- `src/clone.rs` ❌
- `src/commit.rs` ❌
- `src/fetch.rs` ❌
- `src/log.rs` ❌
- `src/merge.rs` ❌
- `src/open.rs` ❌

(All operations now in runtime.rs)

## Key Bugs Being Fixed

### From b.rs/d.rs:

1. **Wrong spawn mechanism** (line 38)
   - Using `tokio::spawn()` for blocking I/O
   - Fix: Use `tokio::task::spawn_blocking()`

2. **Broken log() streaming** (lines 410-467)
   - Tries to use non-existent `.worktree().tx().0.send()`
   - Fix: Proper mpsc channel implementation

3. **Hardcoded panics**
   - Multiple `.expect()` and `.unwrap()` calls
   - Fix: Proper `?` error propagation

4. **Ignored option fields**
   - Several opts fields marked with `_`
   - Fix: Implement all option handling

## Key Features Being Added

### Performance
- ✅ Arc-based repository handles (100× faster)
- ✅ True streaming with backpressure
- ✅ Zero allocation for handle sharing
- ✅ Optimal memory layout

### Architecture
- ✅ Trait-based service abstraction
- ✅ Mockable for testing
- ✅ Clean separation of concerns
- ✅ Idiomatic Rust patterns

### Completeness
- ✅ All option flags implemented
- ✅ All error paths handled
- ✅ Comprehensive error types
- ✅ Full test coverage

## Quality Standards

**Every line of code must:**
- Have zero `unwrap()` or `expect()` (in src/)
- Use proper `?` error propagation
- Have comprehensive error handling
- Be performance-optimized (#[inline] where appropriate)
- Be fully documented
- Be covered by tests

**No compromises on:**
- Performance (zero allocation goal)
- Correctness (all features work)
- Completeness (no TODOs/FIXMEs)
- Testing (>90% coverage)
- Documentation (rustdoc for all public APIs)

## Success Criteria

**Code Quality:**
- ✅ Zero clippy warnings
- ✅ Zero test failures
- ✅ Zero documentation warnings
- ✅ Zero unwrap/expect in src/

**Performance:**
- ✅ 10-100× faster than old implementation
- ✅ <100ms for 100 sequential operations
- ✅ <10ns per handle clone
- ✅ No memory leaks

**Completeness:**
- ✅ All 9 Git operations fully implemented
- ✅ All option flags work correctly
- ✅ All error types properly converted
- ✅ Streaming works with real channels

**Architecture:**
- ✅ Trait-based abstraction in place
- ✅ Free functions still work (backward compat)
- ✅ Clean module structure
- ✅ Comprehensive documentation

## Estimated Total Time

**Optimistic:** 30-40 hours  
**Realistic:** 40-50 hours  
**Conservative:** 50-60 hours

**Breakdown:**
- Coding: 25-35 hours
- Testing: 10-15 hours
- Documentation: 5-8 hours
- Review & Polish: 5-10 hours

## Risk Mitigation

### Risk: Breaking existing users
**Mitigation:** Keep free function API, test backward compatibility

### Risk: Performance regression
**Mitigation:** Benchmark before/after, set hard targets

### Risk: Incomplete features
**Mitigation:** Comprehensive checklist, no task complete until verified

### Risk: Hidden bugs
**Mitigation:** Five-pass review, edge case testing, integration tests

## Getting Started


**Start with Task 01**, then proceed sequentially:

1. Read task file completely
2. Use sequential thinking to plan approach
3. Implement with zero compromises
4. Test thoroughly before moving to next task
5. Review five times before calling "complete"

**Never:**
- Skip steps
- Leave TODOs
- Use unwrap/expect in src/
- Make simplifying assumptions
- Rush to completion

**Always:**
- Verify against quality standards
- Test edge cases
- Document thoroughly
- Review code five times
- Ensure elegance and performance

## Final Notes

This is a **quality over speed** project. The goal is to create the absolute best implementation possible - zero allocation, blazing fast, elegant, ergonomic, fully tested, comprehensively documented.

Take the time to do it right. Use ultrathink. Review multiple times. Test extensively. Make it perfect.

**The result will be:**
- A production-ready runtime implementation
- 10-100× performance improvement
- Clean, testable architecture
- Zero technical debt
- Code you're proud of

## Quick Reference

**Task Files:**
- `00-overview.md` ← You are here
- `01-async-task-refactor.md` → Start here
- `02-repohandle-arc-migration.md`
- `03-trait-service-layer.md`
- `04-runtime-implementation.md`
- `05-integration-cleanup.md`
- `06-verification-testing.md`

**Commands:**
```bash
# Start fresh
cd /path/to/gitgix

# Work on tasks
cat task/01-async-task-refactor.md

# Validate
cargo check
cargo clippy -- -D warnings
cargo test
cargo bench

# Complete
rm src/a.rs src/b.rs src/c.rs src/d.rs
git commit -m "feat: trait-based runtime with Arc handles"
```

---

**Let's build something exceptional. 🚀**
