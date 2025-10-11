# STUB_5: Implement Local Repository Metrics Collection

## OBJECTIVE

Implement local repository metrics collection in `src/search_repositories.rs` to populate the `LocalMetrics` structure. Currently, this field is set to `None` in the repository enrichment process.

## PRIORITY

**MEDIUM** - Enhances repository search quality but not critical for core git operations

## CONSTRAINTS

- DO NOT write unit tests (separate team responsibility)
- DO NOT write integration tests (separate team responsibility)
- DO NOT write benchmarks (separate team responsibility)
- Focus solely on `src/search_repositories.rs` modifications

## CURRENT STATE

**File:** `src/search_repositories.rs:805`

```rust
local_metrics: None, // Simplified for now
```

The `LocalMetrics` structure is defined (lines 218-227) but never populated:
```rust
pub struct LocalMetrics {
    pub readme_quality: ReadmeMetrics,
    pub code_quality: CodeQualityMetrics,
    pub test_metrics: TestMetrics,
    pub ci_cd_metrics: CiCdMetrics,
    pub documentation_metrics: DocumentationMetrics,
    pub security_metrics: SecurityMetrics,
    pub dependency_metrics: DependencyMetrics,
    pub structure_metrics: StructureMetrics,
}
```

## SUBTASKS

### SUBTASK 1: Create Metrics Collection Function

Create a new function to collect local metrics from a cloned repository:

```rust
async fn collect_local_metrics(repo_path: &Path) -> Option<LocalMetrics>
```

**Location:** Add near other helper functions in `src/search_repositories.rs`

### SUBTASK 2: Implement README Metrics Collection

Analyze README file(s) to populate `ReadmeMetrics`:
- Check if README exists (case-insensitive search)
- Count sections (markdown headers)
- Count code blocks, links, images, badges
- Detect key sections (installation, usage, API docs, etc.)
- Calculate quality score based on completeness

**Files to check:** README.md, README.txt, README

### SUBTASK 3: Implement Code Quality Metrics

Analyze source code to populate `CodeQualityMetrics`:
- Count total lines, code lines, comments, blank lines
- Calculate comment ratio
- Detect programming languages and file counts
- Estimate average function length
- Basic complexity metrics (if feasible)

**Note:** This can be simplified - exact metrics less important than reasonable estimates.

### SUBTASK 4: Implement Test Metrics Collection

Detect and analyze test infrastructure for `TestMetrics`:
- Check for test directories (test, tests, spec, __tests__)
- Count test files
- Detect test frameworks (jest, pytest, cargo test, etc.)
- Estimate test coverage based on test-to-code ratio
- Identify test types (unit, integration, e2e)

### SUBTASK 5: Implement CI/CD Metrics Collection

Analyze CI/CD configuration for `CiCdMetrics`:
- Check for CI config files:
  - .github/workflows/
  - .gitlab-ci.yml
  - .circleci/config.yml
  - .travis.yml
  - Jenkinsfile
- Count workflow files
- Detect automation features (deployment, security scanning, etc.)

### SUBTASK 6: Implement Documentation Metrics

Analyze documentation for `DocumentationMetrics`:
- Check for docs/ directory
- Count documentation files
- Detect documentation generators (Sphinx, JSDoc, rustdoc, etc.)
- Check for API documentation
- Check for examples/ directory

### SUBTASK 7: Implement Security Metrics

Analyze security practices for `SecurityMetrics`:
- Check for SECURITY.md
- Detect security scanning configs (Dependabot, Snyk, etc.)
- Check for vulnerability reports
- Detect security-related CI workflows

### SUBTASK 8: Implement Dependency Metrics

Analyze dependencies for `DependencyMetrics`:
- Parse dependency files (package.json, Cargo.toml, requirements.txt, etc.)
- Count total dependencies
- Count dev dependencies
- Detect outdated dependencies (if feasible)
- Check for dependency lock files

### SUBTASK 9: Implement Structure Metrics

Analyze repository structure for `StructureMetrics`:
- Count directories and files
- Detect monorepo structure
- Check for standard directories (src, lib, bin, etc.)
- Analyze project organization

### SUBTASK 10: Integrate Metrics Collection

Update the enrichment function to call metrics collection:
- Replace `local_metrics: None` with actual collection
- Handle errors gracefully (return None on failure)
- Add timeout to prevent hanging on large repos
- Log errors for debugging

**Location:** `src/search_repositories.rs:805`

### SUBTASK 11: Remove Stub Comment

Clean up:
- Remove "Simplified for now" comment at line 805
- Add documentation explaining metrics collection

## DEFINITION OF DONE

- [ ] All `LocalMetrics` sub-structures can be populated
- [ ] Metrics collection function implemented
- [ ] Integration with enrichment process complete
- [ ] Graceful error handling (returns None on failure)
- [ ] Timeout protection for large repositories
- [ ] Stub comment removed
- [ ] Code compiles without errors
- [ ] NO test code written
- [ ] NO benchmark code written

## RESEARCH NOTES

### Metrics Collection Strategy:
- Use file system walking for directory analysis
- Parse common file formats (JSON, TOML, YAML)
- Use regex for pattern detection (badges, links, etc.)
- Keep analysis lightweight - estimates over precision

### Performance Considerations:
- Set reasonable timeout (5-10 seconds max)
- Limit file reads (don't read entire codebase)
- Use sampling for large repositories
- Cache results if possible

### Common File Patterns to Detect:
- **Test files:** `*_test.*`, `test_*.py`, `*.spec.js`, `*.test.ts`
- **CI files:** `.github/workflows/*.yml`, `.gitlab-ci.yml`
- **Docs:** `docs/**/*`, `*.md`, `examples/**/*`
- **Dependencies:** `package.json`, `Cargo.toml`, `requirements.txt`, `go.mod`

## IMPLEMENTATION STRATEGY

1. Create skeleton function that returns default/empty metrics
2. Implement one metric category at a time
3. Test each category independently
4. Integrate into enrichment process
5. Add error handling and timeouts
6. Clean up stub comment

## COMPLEXITY ASSESSMENT

This is a large task. Consider if it can be completed in one session:
- **Estimated time:** 6-8 hours for complete implementation
- **Risk:** May be too large for single session

## ALTERNATIVE: Split into Multiple Tasks

If this proves too large, split into:

**STUB_5A:** Basic Metrics (README, Code Quality, Structure)
- Implement 3 simpler metric categories
- Integration with enrichment

**STUB_5B:** Testing and CI Metrics
- Test metrics collection
- CI/CD metrics collection

**STUB_5C:** Documentation and Dependencies
- Documentation metrics
- Dependency analysis
- Security metrics

## MINIMUM VIABLE IMPLEMENTATION

If time is limited, focus on:
1. README metrics (most visible)
2. Basic code quality (line counts, languages)
3. Test detection (has_tests boolean)
4. CI detection (has_ci boolean)

Use simplified/estimated values for complex metrics:
- Skip cyclomatic complexity
- Skip duplicate code detection
- Use simple heuristics instead of deep analysis

## RELATED FILES

- `src/search_repositories.rs` (primary modification target)
- May need to add helper modules for parsing
- Check existing file analysis patterns in codebase
