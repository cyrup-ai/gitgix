/// Example demonstrating the search_repositories convenience function
///
/// This shows ALL metrics being collected and returned, including:
/// - vulnerable_dependencies
/// - outdated_dependencies
/// - security_advisories
/// - And all other code quality metrics

use gitgix::{search_repositories, SearchQuery};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Get GitHub token from environment
    let token = std::env::var("GITHUB_TOKEN")
        .expect("GITHUB_TOKEN environment variable must be set");

    // Create search query
    let query = SearchQuery {
        terms: vec!["rust".to_string(), "web".to_string()],
        language: Some("Rust".to_string()),
        min_stars: 100,
        exclude_forks: true,
        exclude_archived: true,
        ..Default::default()
    };

    println!("🔍 Searching GitHub for Rust web frameworks...\n");

    // Call the simple convenience function
    let output = search_repositories(&token, query).await?;

    println!("✅ Search completed successfully!");
    println!("   Total results: {}", output.metadata.total_results);
    println!("   Processing time: {}ms", output.metadata.processing_time_ms);
    println!("   Cache hit rate: {:.1}%\n", output.metadata.cache_hit_rate * 100.0);

    // Display results with ALL metrics
    for (i, repo) in output.results.iter().enumerate() {
        println!("{}. {} ⭐ {}", i + 1, repo.full_name, repo.stars);
        println!("   {}", repo.description.as_deref().unwrap_or("No description"));
        println!("   URL: {}", repo.url);
        println!("   Quality Score: {:.2}/1.0", repo.quality_metrics.overall_score);

        // Show local metrics if available
        if let Some(ref metrics) = repo.local_metrics {
            println!("\n   📊 Code Metrics:");
            println!("      Lines of code: {}", metrics.code_quality.code_lines);
            println!("      Comment ratio: {:.1}%", metrics.code_quality.comment_ratio * 100.0);
            println!("      Test coverage: {:.1}%", metrics.test_metrics.test_coverage_estimate * 100.0);

            println!("\n   🔒 Security Metrics:");
            println!("      Security policy: {}", if metrics.security_metrics.security_policy { "✅" } else { "❌" });
            println!("      Dependency scanning: {}", if metrics.security_metrics.dependency_scanning { "✅" } else { "❌" });
            println!("      Signed commits: {:.1}%", metrics.security_metrics.signed_commits_ratio * 100.0);
            println!("      Security advisories: {}", metrics.security_metrics.security_advisories);

            println!("\n   📦 Dependency Metrics:");
            println!("      Total dependencies: {}", metrics.dependency_metrics.total_dependencies);
            println!("      Direct dependencies: {}", metrics.dependency_metrics.direct_dependencies);
            println!("      Dev dependencies: {}", metrics.dependency_metrics.dev_dependencies);
            println!("      🚨 Vulnerable dependencies: {}", metrics.dependency_metrics.vulnerable_dependencies);
            println!("      ⚠️  Outdated dependencies: {}", metrics.dependency_metrics.outdated_dependencies);
            println!("      Freshness score: {:.2}/1.0", metrics.dependency_metrics.dependency_freshness_score);
            println!("      Package managers: {}", metrics.dependency_metrics.package_managers.join(", "));
            println!("      Lock files present: {}", if metrics.dependency_metrics.lock_files_present { "✅" } else { "❌" });

            println!("\n   📚 Documentation:");
            println!("      README quality: {:.1}/100", metrics.readme_quality.quality_score);
            println!("      Has docs folder: {}", if metrics.documentation_metrics.has_docs_folder { "✅" } else { "❌" });
            println!("      Changelog: {}", if metrics.documentation_metrics.changelog_exists { "✅" } else { "❌" });

            println!("\n   🔧 CI/CD:");
            println!("      Has CI: {}", if metrics.ci_cd_metrics.has_ci { "✅" } else { "❌" });
            println!("      CI providers: {}", metrics.ci_cd_metrics.ci_providers.join(", "));
            println!("      Build status: {}", metrics.ci_cd_metrics.build_status);
        }

        println!("\n{}", "─".repeat(80));
        println!();
    }

    Ok(())
}
