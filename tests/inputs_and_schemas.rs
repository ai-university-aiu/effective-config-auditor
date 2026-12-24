// Import the JSON value - Purpose: Read documents
use serde_json::Value;
// Import the process runner - Purpose: Run the built program
use std::process::Command;

// Define a function called schema_check with a schema name and a document - Purpose: Validate one document
fn schema_check(schema: &str, document: &Value) {
    // Read the schema file - Purpose: The published schema is what is tested
    let text = std::fs::read_to_string(format!("{}/schemas/{schema}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // Build the validator - Purpose: Compile the schema
    let validator = jsonschema::validator_for(&serde_json::from_str(&text).unwrap()).unwrap();
    // Check the document - Purpose: Fail with the first problem
    if let Err(problem) = validator.validate(document) { panic!("{schema}: {problem} in {document}"); }
}

// Define a function called read with a path inside the conformance folder - Purpose: Load a sample file
fn read(path: &str) -> Value {
    // Read and parse - Purpose: Samples are JSON
    serde_json::from_str(&std::fs::read_to_string(format!("{}/conformance/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the schemas - Purpose: Samples and every recorded output match their schemas
fn schemas_describe_inputs_and_outputs() {
    // Check the input samples - Purpose: The three settings files
    for (schema, path) in [("key_map", "inputs/key_map.json"), ("policy", "inputs/policy.json"), ("read_keys", "inputs/read_keys.json")] { schema_check(schema, &read(path)); }
    // Check every recorded output - Purpose: Choose the schema by shape
    for case in read("cases.json").as_array().unwrap() {
        // Load the recorded output - Purpose: What the program really writes
        let document = read(&format!("expected/{}.json", case["name"].as_str().unwrap()));
        // Choose the schema - Purpose: Error, explanation or comparison
        let schema = if document.get("error_kind").is_some() { "error_response" } else if document.get("log_mentions").is_some() { "explanation_report" } else { "comparison_report" };
        // Validate - Purpose: The contract holds
        schema_check(schema, &document);
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for size limits - Purpose: Oversized inputs are refused as unreadable
fn inputs_over_the_limit_exit_three() {
    // Make a private folder - Purpose: Keep test files apart
    let folder = std::env::temp_dir().join(format!("effective_config_auditor_limit_{}", std::process::id()));
    // Create it - Purpose: Hold the big file
    std::fs::create_dir_all(&folder).unwrap();
    // Write a file just over four mebibytes - Purpose: Cross the configuration limit
    std::fs::write(folder.join("big.yaml"), vec![b'#'; 4 * 1024 * 1024 + 1]).unwrap();
    // Run explain on it - Purpose: One source is enough
    let result = Command::new(env!("CARGO_BIN_EXE_effective_config_auditor")).args(["explain", "--key", "a", "--declared", "big.yaml"]).current_dir(&folder).output().unwrap();
    // Remove the folder - Purpose: Leave nothing behind
    std::fs::remove_dir_all(&folder).unwrap();
    // Check the code - Purpose: Unreadable input
    assert_eq!(result.status.code(), Some(3));
}
