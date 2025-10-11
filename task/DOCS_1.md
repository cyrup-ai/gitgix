# DOCS_1: Correct False Documentation Claims

**OBJECTIVE**: Fix inaccurate documentation in src/c.rs and src/b.rs/d.rs that makes false claims about code completeness and design patterns.

**PRIORITY**: LOW - Documentation only, but misleading.

---

## SUBTASK 1: Fix Completeness Claim in src/c.rs

**Location**: `src/c.rs:5-6`

**Current Code**:
```rust
//! This module defines *all* shared domain types, error handling, option
//! structs, and the central `GitGixService` trait that were referenced by the
//! concrete runtime in **C‑2**.  It is 100 % complete and free of stubs,
//! placeholders, or future‑work notes.
```

**What Needs to Change**:
Replace false claim with accurate status description.

**Implementation**:
```rust
//! This module defines the shared domain types, error handling, option
//! structs, and the central `GitGixService` trait that provide the public
//! API for the GitGix service.
//!
//! ## Implementation Status
//!
//! The API surface is stable, but some implementations have known limitations:
//! - Add/commit operations require proper index handling
//! - Checkout operations need full worktree update support
//! - Merge operations need proper ancestry checking
//! - Path filtering in log operations is pending
//!
//! See individual module documentation and GitHub issues for details.
```

**Why**: Original claim is demonstrably false given the TODOs and incomplete implementations found.

---

## SUBTASK 2: Fix spawn_blocking Documentation in src/b.rs

**Location**: `src/b.rs:6`

**Current Code**:
```rust
//! dedicated blocking pool – thus upholding the "absolutely no spawn_blocking"
```

**What Needs to Change**:
Replace with accurate description of threading model.

**Implementation**:
```rust
//! dedicated blocking operations use tokio::spawn_blocking for proper async integration.
```

**Why**: Code actually uses spawn_blocking in async_task.rs:42 and log.rs:69, making the claim false.

---

## SUBTASK 3: Fix spawn_blocking Documentation in src/d.rs

**Location**: `src/d.rs:6`

**Current Code**:
```rust
//! dedicated blocking pool – thus upholding the "absolutely no spawn_blocking"
```

**What Needs to Change**:
Same as SUBTASK 2.

**Implementation**:
```rust
//! dedicated blocking operations use tokio::spawn_blocking for proper async integration.
```

**Why**: Same rationale as SUBTASK 2.

---

## SUBTASK 4: Review src/async_task.rs Documentation

**Location**: `src/async_task.rs:1-3`

**What Needs to Change**:
Verify documentation accurately describes the use of spawn_blocking.

**Current Code**:
```rust
//! Async task and stream abstractions for GitGix operations.
//!
//! Channel-based design for zero-allocation async coordination.
```

**Implementation** (if needed):
Add clarification:
```rust
//! Async task and stream abstractions for GitGix operations.
//!
//! Channel-based design for zero-allocation async coordination.
//! Blocking git operations are executed via tokio::spawn_blocking
//! to prevent blocking the async runtime.
```

**Why**: Makes threading model explicit.

---

## SUBTASK 5: Add Top-Level Implementation Status Comment

**Location**: `src/lib.rs` or main module documentation

**What Needs to Change**:
Add clear status documentation at the crate level.

**Implementation**:
```rust
//! # Implementation Status
//!
//! This crate is under active development. Core functionality is present but
//! some operations have known limitations:
//!
//! - ✓ Repository initialization and opening
//! - ✓ Branch operations
//! - ✓ Fetch and clone operations
//! - ⚠ Add operations (basic functionality, gitignore pending)
//! - ⚠ Commit operations (basic functionality)
//! - ⚠ Checkout operations (HEAD movement only, worktree update pending)
//! - ⚠ Merge operations (ancestry checking needs enhancement)
//! - ⚠ Log operations (path filtering pending)
//!
//! See TURD.md or GitHub issues for detailed status and roadmap.
```

**Why**: Sets clear expectations for users of the crate.

---

## DEFINITION OF DONE

- [ ] src/c.rs no longer claims 100% completeness
- [ ] src/b.rs accurately describes threading model
- [ ] src/d.rs accurately describes threading model
- [ ] src/async_task.rs clearly documents spawn_blocking usage
- [ ] Top-level documentation provides implementation status
- [ ] No false claims remain in documentation
- [ ] Code still compiles (doc changes only)

---

## RESEARCH NOTES

### Documentation Standards

Rust documentation conventions:
- Use `///` for public API documentation
- Use `//!` for module-level documentation
- Be honest about limitations
- Link to issues for known problems

### Status Indicators

Common conventions:
- ✓ Complete and tested
- ⚠ Working but with limitations
- ✗ Not implemented
- 🚧 Under active development

### spawn_blocking Rationale

Using `tokio::spawn_blocking` is the **correct** approach for integrating synchronous libraries (like gix) with async Rust. The documentation should reflect this is a deliberate design choice, not a limitation.

Alternative would be maintaining a separate thread pool, which adds complexity without benefit for most use cases.

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Change any implementation code
- Add TODO comments (documentation should describe current state)

**DO**:
- Be honest about implementation status
- Use clear, professional language
- Link to tracking issues where appropriate
- Make it easy for users to understand what works and what doesn't
