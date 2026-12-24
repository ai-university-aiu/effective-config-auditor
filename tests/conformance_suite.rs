// Import the JSON value - Purpose: Read the case list and the output
use serde_json::Value;
// Import the process runner - Purpose: Run the built program as a user would
use std::process::Command;

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the conformance cases - Purpose: Fixed inputs give fixed exit codes, findings and bytes
fn conformance_cases_match() {
    // Find the conformance folder - Purpose: Paths in reports are relative to it
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/conformance");
    // Read the case list - Purpose: Every case is data
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(format!("{folder}/cases.json")).unwrap()).unwrap();
    // Run every case - Purpose: One program run each
    for case in cases.as_array().unwrap() {
        // Take the name - Purpose: Name failures
        let name = case["name"].as_str().unwrap();
        // Take the arguments - Purpose: The command line under test
        let arguments: Vec<&str> = case["arguments"].as_array().unwrap().iter().map(|item| item.as_str().unwrap()).collect();
        // Run the program - Purpose: From the conformance folder
        let result = Command::new(env!("CARGO_BIN_EXE_effective_config_auditor")).args(&arguments).current_dir(folder).output().unwrap();
        // Check the exit code - Purpose: The contract
        assert_eq!(result.status.code(), case["exit_code"].as_i64().map(|code| code as i32), "{name}: {}", String::from_utf8_lossy(&result.stderr));
        // Choose the stream that holds the document - Purpose: Errors go to the error stream
        let bytes = if result.stdout.is_empty() { &result.stderr } else { &result.stdout };
        // Read the document - Purpose: Check the hand written expectation
        let document: Value = serde_json::from_slice(bytes).unwrap();
        // Summarize the findings - Purpose: Key and kind pairs
        let found: Vec<String> = document["findings"].as_array().map(|list| list.iter().map(|item| format!("{}:{}", item["key"].as_str().unwrap(), item["kind"].as_str().unwrap())).collect()).unwrap_or_default();
        // Read the expected pairs - Purpose: Written by hand
        let expected: Vec<String> = case["findings"].as_array().unwrap().iter().map(|item| item.as_str().unwrap().to_string()).collect();
        // Compare the pairs - Purpose: Meaning first
        assert_eq!(found, expected, "{name}");
        // Compare the recorded bytes - Purpose: Output is stable
        assert_eq!(String::from_utf8_lossy(bytes), std::fs::read_to_string(format!("{folder}/expected/{name}.json")).unwrap_or_default(), "{name}");
    }
}
