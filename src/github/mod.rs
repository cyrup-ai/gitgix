//! GitHub API operations module
//!
//! Provides GitHub API operations using the octocrab library.

pub mod client;
pub mod error;
pub mod util;

// Re-export client types
pub use client::{GitHubClient, GitHubClientBuilder};

// Re-export error types
pub use error::{GitHubError, GitHubResult};
pub use util::spawn_task;

// GitHub API operations - Issues
pub mod add_issue_comment;
pub mod create_issue;
pub mod get_issue;
pub mod get_issue_comments;
pub mod list_issues;
pub mod search_issues;
pub mod update_issue;

// GitHub API operations - Pull Requests
pub mod add_pull_request_review_comment;
pub mod create_pull_request;
pub mod create_pull_request_review;
pub mod get_pull_request_comments;
pub mod get_pull_request_files;
pub mod get_pull_request_reviews;
pub mod get_pull_request_status;
pub mod merge_pull_request;
pub mod request_copilot_review;
pub mod update_pull_request;

// GitHub API operations - Repositories
pub mod create_branch;
pub mod create_or_update_file;
pub mod create_repository;
pub mod fork_repository;
pub mod get_commit;
pub mod get_file_contents;
pub mod list_branches;
pub mod list_commits;
pub mod push_files;
pub mod search_code;
pub mod search_repositories;

// GitHub API operations - Users
pub mod get_me;
pub mod search_users;

// GitHub API operations - Security
pub mod code_scanning_alerts;
pub mod secret_scanning_alerts;

// Re-export all operation functions
pub use add_issue_comment::add_issue_comment;
pub use create_issue::create_issue;
pub use get_issue::get_issue;
pub use get_issue_comments::get_issue_comments;
pub use list_issues::list_issues;
pub use search_issues::search_issues;
pub use update_issue::update_issue;

pub use add_pull_request_review_comment::add_pull_request_review_comment;
pub use create_pull_request::create_pull_request;
pub use create_pull_request_review::create_pull_request_review;
pub use get_pull_request_comments::get_pull_request_comments;
pub use get_pull_request_files::get_pull_request_files;
pub use get_pull_request_reviews::get_pull_request_reviews;
pub use get_pull_request_status::get_pull_request_status;
pub use merge_pull_request::merge_pull_request;
pub use request_copilot_review::request_copilot_review;
pub use update_pull_request::update_pull_request;

pub use create_branch::create_branch;
pub use create_or_update_file::create_or_update_file;
pub use create_repository::create_repository;
pub use fork_repository::fork_repository;
pub use get_commit::get_commit;
pub use get_file_contents::get_file_contents;
pub use get_me::get_me;
pub use list_branches::list_branches;
pub use list_commits::list_commits;
pub use push_files::push_files;
pub use search_code::search_code;
pub use search_users::{search_users, SearchOrder, UserSearchSort};

pub use code_scanning_alerts::{get_code_scanning_alert, list_code_scanning_alerts};
pub use secret_scanning_alerts::{get_secret_scanning_alert, list_secret_scanning_alerts};

// Re-export search functionality
pub use search_repositories::{
    search_repositories, search_repositories_with_config, ActivityMetrics, CiCdMetrics,
    CodeQualityMetrics, DependencyMetrics, DocumentationMetrics, GithubSearch, LocalMetrics,
    MetadataInfo, Output, QualityMetrics, ReadmeMetrics, RepositoryResult, SearchConfig,
    SearchError, SearchProvider, SearchQuery, SearchSession, SecurityMetrics, StructureMetrics,
    TestMetrics,
};
