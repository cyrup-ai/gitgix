# PANIC_2: Fix Unsafe Owner Access in search_repositories.rs

**OBJECTIVE**: Replace unsafe `.unwrap()` call on optional repository owner with proper error handling.

**PRIORITY**: CRITICAL - Will panic if repository metadata lacks owner information.

---

## SUBTASK 1: Locate and Fix Owner Unwrap

**Location**: `src/search_repositories.rs:746`

**Current Code**:
```rust
.repos(&repo.owner.as_ref().unwrap().login, &repo.name)
```

**What Needs to Change**:
Replace `.unwrap()` with proper error handling that returns a meaningful error when owner is None.

**Why**: Some repository types or API responses may not include owner information, causing panics.

**Implementation**:
```rust
let owner_login = repo.owner.as_ref()
    .ok_or_else(|| SearchError::InvalidQuery {
        details: format!("Repository {} has no owner information", repo.name)
    })?
    .login.clone();

octocrab.repos(&owner_login, &repo.name)
```

---

## SUBTASK 2: Verify Error Type Usage

**What Needs to Change**:
Ensure `SearchError::InvalidQuery` is the appropriate error variant for this case.

**Action Required**:
- Review SearchError enum definition (around line 70-102)
- Confirm InvalidQuery is semantically correct
- If not, use SearchError::ApiError or create new variant

**Why**: Error should accurately represent the problem (missing data vs API failure vs invalid input).

---

## SUBTASK 3: Search for Other Owner Access Patterns

**What Needs to Change**:
Scan the entire `search_repositories.rs` file for other instances of unsafe owner access.

**Action Required**:
```bash
# Search for similar patterns
grep -n "owner.*unwrap" src/search_repositories.rs
grep -n "owner.as_ref()" src/search_repositories.rs
```

**Implementation**: Fix any other instances found using the same pattern from SUBTASK 1.

**Why**: Ensure comprehensive fix across the entire module.

---

## DEFINITION OF DONE

- [ ] No `.unwrap()` on `repo.owner` at line 746
- [ ] Proper error handling returns meaningful error message
- [ ] No other unsafe owner access patterns in the file
- [ ] Code compiles without warnings
- [ ] Error type is semantically appropriate

---

## RESEARCH NOTES

### octocrab Types
- `Repository::owner` is `Option<User>`
- `User::login` is `String`
- API responses may omit owner for certain repository types (forks, mirrors, etc.)

### SearchError Variants
From TURD.md analysis:
```rust
pub enum SearchError {
    ApiError(String),
    LocalAnalysisError(String),
    RateLimitExceeded { remaining: u32, reset_time: DateTime<Utc> },
    InvalidQuery { details: String },
    // ... other variants
}
```

---

## REQUIREMENTS

**DO NOT**:
- Write any unit tests (separate team handles testing)
- Write any benchmarks (separate team handles benchmarks)
- Change API response parsing logic

**DO**:
- Maintain existing functionality
- Provide clear error messages
- Handle edge cases gracefully
