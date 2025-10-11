# ⚠️ CHECKOUT_1: MANDATORY FULL IMPLEMENTATION ⚠️

## 🔴 NON-OPTIONAL - MUST BE FULLY IMPLEMENTED 🔴

This feature is **CRITICAL** and **MANDATORY**. There are NO shortcuts, NO stubs, and NO "simplified implementations" acceptable.

**CURRENT STATUS: BROKEN** - The checkout operation only moves HEAD but does NOT update files. This renders the entire feature useless.

---

## USER OBJECTIVE

**When a user runs checkout, files in the working directory MUST change to match the checked-out commit.**

Currently:
- ✅ HEAD moves to the target reference
- ❌ **Files stay unchanged** (BROKEN - makes checkout completely non-functional)

This is like implementing a car that moves the steering wheel but doesn't turn the wheels.

---

## EXISTING CODEBASE PATTERNS (DO NOT DUPLICATE)

Before implementing, understand what already exists in this codebase:

### 1. RepoHandle Wrapper ([src/lib.rs:120-175](../src/lib.rs))
```rust
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

impl RepoHandle {
    pub fn raw(&self) -> &gix::Repository {
        &self.inner
    }
}
```
**Usage in checkout**: Access the gix Repository via `repo.raw()`

### 2. AsyncTask Pattern ([src/async_task.rs:28-43](../src/async_task.rs))
```rust
AsyncTask::spawn(move || {
    // blocking git operation
})