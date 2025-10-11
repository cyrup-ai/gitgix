# TODO: Fix All Cargo Check Errors and Warnings

## ERRORS (19)

1. [ ] **tokio_stream dependency missing** - src/github/search_repositories.rs:32 - need to add tokio-stream to Cargo.toml
2. [ ] **RepositorySearchResult not in octocrab::models** - src/github/search_repositories.rs:22 - find correct type in octocrab source
3. [ ] **search_repositories function not exported** - src/github/mod.rs:66 - verify module exports
4. [ ] **GitGixService not found** - src/runtime/runtime.rs:18 - remove or fix import
5. [ ] **gix::date::Relative not found** - src/runtime/runtime.rs:109 - check gix API changes
6. [ ] **ReviewComment not in octocrab::params::pulls** - src/github/create_pull_request_review.rs:17 - find correct location
7. [ ] **Reference type not found** - src/github/push_files.rs:22 - use correct import
8. [ ] **PrepareClone not in gix::clone** - src/runtime/runtime.rs:93 - check gix API changes
9. [ ] **PrepareClone not in gix::clone** - src/runtime/runtime.rs:95 - check gix API changes  
10. [ ] **gix::date::Sign not found** - src/runtime/runtime.rs:108 - check gix API changes
11. [ ] **gix::branch not found** - src/runtime/runtime.rs:322 - check gix API changes
12. [ ] **IssueState is private** - src/github/list_issues.rs:5 - import from octocrab::models::IssueState
13. [ ] **IssueState is private** - src/github/update_issue.rs:5 - import from octocrab::models::IssueState
14. [ ] **Repository is private** - src/github/create_repository.rs:5 - import from octocrab::models::Repository
15. [ ] **Repository is private** - src/github/fork_repository.rs:5 - import from octocrab::models::Repository
16. [ ] **Conflicting Display trait for SearchError** - src/github/search_repositories.rs:77,110 - remove manual impl or derive
17. [ ] **is_hidden function not found** - src/github/search_repositories.rs:1100 - implement or import
18. [ ] **is_git_dir function not found** - src/github/search_repositories.rs:1100 - implement or import
19. [ ] **is_vendor_dir function not found** - src/github/search_repositories.rs:1100 - implement or import

## WARNINGS (9)

20. [ ] **unused import Ref** - src/github/push_files.rs:5 - remove or use
21. [ ] **unused import fs::Metadata** - src/github/search_repositories.rs:9 - remove or use
22. [ ] **unused import self** - src/github/search_repositories.rs:29 - remove or use
23. [ ] **unused import JsonValue** - src/github/search_repositories.rs:35 - remove or use
24. [ ] **unused import YamlValue** - src/github/search_repositories.rs:36 - remove or use
25. [ ] **unused import TomlValue** - src/github/search_repositories.rs:37 - remove or use
26. [ ] **unused import remote** - src/github/search_repositories.rs:42 - remove or use
27. [ ] **unused import GixRepository** - src/github/search_repositories.rs:43 - remove or use
28. [ ] **unused imports AsyncStream and AsyncTask** - src/github/search_repositories.rs:46 - remove or use
29. [ ] **unused import Path** - src/runtime/runtime.rs:7 - remove or use

## Total: 19 Errors + 9 Warnings = 28 Items
