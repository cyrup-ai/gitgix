// Simple example to test and understand the current gix API

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing gix API...");

    // Test basic repository operations
    test_repository_operations()?;

    // Test error types
    test_error_types();

    // Test revision parsing
    test_revision_parsing()?;

    println!("API test completed!");
    Ok(())
}

fn test_repository_operations() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing repository operations...");

    let current_dir = std::env::current_dir()?;

    // Test opening a repository
    match gix::open(&current_dir) {
        Ok(repo) => {
            println!("✓ Opened repository at: {:?}", repo.git_dir());

            // Test workdir (not work_dir which is deprecated)
            if let Some(workdir) = repo.workdir() {
                println!("✓ Working directory: {:?}", workdir);
            }

            // Test head operations
            if let Ok(head) = repo.head() {
                println!("✓ HEAD reference loaded");
                if let Some(name) = head.referent_name() {
                    println!("  HEAD points to: {}", name);
                }
            }

            // Test configuration
            let config = repo.config_snapshot();
            if let Ok(user) = config.user() {
                println!("✓ Config user: {:?}", user);
            }
        }
        Err(e) => {
            println!("✗ Failed to open repository: {}", e);
        }
    }

    Ok(())
}

fn test_error_types() {
    println!("Testing error types...");

    // Test what error types are available
    let _: Result<gix::Repository, gix::open::Error> = gix::open("/nonexistent");
    let _: Result<gix::Repository, gix::discover::Error> = gix::discover("/nonexistent");
    let _: Result<gix::Repository, gix::init::Error> = gix::init("/tmp/gix_test");

    println!("✓ Error types identified");
}

fn test_revision_parsing() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing revision parsing...");

    let current_dir = std::env::current_dir()?;
    if let Ok(repo) = gix::open(&current_dir) {
        // Test rev_parse_single (the correct method)
        match repo.rev_parse_single("HEAD") {
            Ok(object) => {
                println!("✓ rev_parse_single worked: {:?}", object.id);

                // Test peeling to commit
                match object.into_commit() {
                    Ok(commit) => {
                        println!("✓ Peeled to commit: {:?}", commit.id());
                        println!("  Author: {:?}", commit.author());
                        if let Some(message) = commit.message() {
                            if let Some(summary) = message.summary() {
                                println!("  Summary: {}", summary);
                            }
                        }
                    }
                    Err(e) => println!("✗ Failed to peel to commit: {}", e),
                }
            }
            Err(e) => println!("✗ rev_parse_single failed: {}", e),
        }

        // Test rev_parse (returns a RevSpec)
        match repo.rev_parse("HEAD") {
            Ok(spec) => {
                println!("✓ rev_parse worked");
                match spec.single() {
                    Ok(id) => println!("  Single ID: {:?}", id),
                    Err(e) => println!("  Not a single revision: {}", e),
                }
            }
            Err(e) => println!("✗ rev_parse failed: {}", e),
        }
    }

    Ok(())
}

fn test_references() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing reference operations...");

    let current_dir = std::env::current_dir()?;
    if let Ok(repo) = gix::open(&current_dir) {
        // Test reference transactions
        match repo.refs.transaction() {
            Ok(transaction) => {
                println!("✓ Created reference transaction");

                // Test LogChange structure to understand the correct fields
                let log_change = gix::refs::transaction::LogChange {
                    mode: gix::refs::transaction::RefLog::AndRefLogId,
                    force_create_reflog: false,
                    message: "test".into(),
                };
                println!("✓ Created LogChange");

                // Test available Target variants
                let target =
                    gix::refs::Target::Peeled(gix::ObjectId::empty_tree(gix::hash::Kind::Sha1));
                println!("✓ Created Target::Peeled");
            }
            Err(e) => println!("✗ Failed to create transaction: {}", e),
        }
    }

    Ok(())
}

fn test_clone_api() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing clone API...");

    // Test URL parsing
    let url_str = "https://github.com/octocat/Hello-World.git";
    match gix::url::parse(url_str.into()) {
        Ok(url) => {
            println!("✓ Parsed URL: {:?}", url);

            // Test prepare_clone
            let temp_dir = "/tmp/test_clone";
            match gix::prepare_clone(url, temp_dir) {
                Ok(prepare) => {
                    println!("✓ prepare_clone succeeded");
                    // Don't actually clone to avoid side effects
                }
                Err(e) => println!("✗ prepare_clone failed: {}", e),
            }
        }
        Err(e) => println!("✗ URL parsing failed: {}", e),
    }

    Ok(())
}

fn test_index_operations() -> Result<(), Box<dyn std::error::Error>> {
    println!("Testing index operations...");

    let current_dir = std::env::current_dir()?;
    if let Ok(repo) = gix::open(&current_dir) {
        // Test index loading
        match repo.index() {
            Ok(index) => {
                println!("✓ Loaded index successfully");

                // Test what methods are available on index
                println!("  Index entries: {}", index.entries().len());
            }
            Err(e) => println!("✗ Failed to load index: {}", e),
        }
    }

    Ok(())
}

fn test_time_conversion() {
    println!("Testing time conversion...");

    // Test gix time creation
    let gix_time = gix::date::Time::now_local_or_utc();
    println!("✓ Gix time: {:?}", gix_time);

    // Test conversion to DateTime<Utc>
    let datetime: chrono::DateTime<chrono::Utc> = gix_time.into();
    println!("✓ Converted to DateTime: {}", datetime);
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_gix_types() {
        // Just test that basic gix types compile
        let _: Option<gix::Repository> = None;
        let _: Option<gix::open::Error> = None;
        let _: Option<gix::discover::Error> = None;
        let _: Option<gix::init::Error> = None;
    }
}
