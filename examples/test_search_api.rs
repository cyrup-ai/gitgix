// Test what's actually exported from the search_repositories API

use gitgix::*;

fn main() {
    // Try to use search_repositories as a function
    // This should fail if it doesn't exist
    
    // Method 1: Try as direct function call
    let _ = search_repositories;
    
    println!("search_repositories exists!");
}
