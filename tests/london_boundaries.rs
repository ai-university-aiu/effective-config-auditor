// Import the command line - Purpose: Drive whole commands against a stand-in storage
use effective_config_auditor::command_line::command_line_execute;
// Import the error helpers - Purpose: The stand-in fails like a real adapter
use effective_config_auditor::error_model::{error_model_input, Outcome};
// Import the storage trait - Purpose: The boundary that is replaced
use effective_config_auditor::storage::Storage;
// Import the interior mutability cell - Purpose: Record calls through a shared reference
use std::cell::RefCell;
// Import the ordered map - Purpose: Hold the pretend files
use std::collections::BTreeMap;

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Default)]
// Define the structure called RecordingStorage - Purpose: A stand-in that records every call
struct RecordingStorage {
    // Field holding the pretend files - Purpose: Served to reads
    files: BTreeMap<String, Vec<u8>>,
    // Field holding the calls - Purpose: Verify the conversation with storage
    calls: RefCell<Vec<String>>,
    // Field holding the written bytes - Purpose: Verify what was saved
    written: RefCell<Vec<u8>>,
}

// Implement the storage trait - Purpose: Stand in for real storage
impl Storage for RecordingStorage {
    // Define reading - Purpose: Record the location and limit, then serve or fail
    fn storage_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Order and limits matter
        self.calls.borrow_mut().push(format!("read {location} {limit}"));
        // Serve the file or fail - Purpose: A missing file is unreadable input
        self.files.get(location).cloned().ok_or_else(|| error_model_input("cannot read"))
    }
    // Define writing - Purpose: Record the location and the bytes
    fn storage_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Verify the target
        self.calls.borrow_mut().push(format!("write {location}"));
        // Keep the bytes - Purpose: Verify the content
        self.written.borrow_mut().extend_from_slice(bytes);
        // Report success - Purpose: Nothing can fail here
        Ok(())
    }
}

// Define a function called run with a storage and arguments - Purpose: Run one command and capture both streams
fn run(storage: &RecordingStorage, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: The program name comes first
    let list: Vec<String> = std::iter::once("effective_config_auditor").chain(arguments.iter().copied()).map(str::to_string).collect();
    // Prepare the streams - Purpose: Capture output and errors
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    // Execute - Purpose: Same door the program uses
    let code = command_line_execute(&list, storage, &mut output, &mut errors);
    // Return the results - Purpose: Text is easier to check
    (code, String::from_utf8(output).unwrap(), String::from_utf8(errors).unwrap())
}

// Define a function called storage_with with file pairs - Purpose: Build a stand-in quickly
fn storage_with(files: &[(&str, &str)]) -> RecordingStorage {
    // Collect the files - Purpose: Fill the pretend store
    RecordingStorage { files: files.iter().map(|(name, text)| (name.to_string(), text.as_bytes().to_vec())).collect(), ..Default::default() }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the read conversation - Purpose: Each input is read once with its limit
fn london_reads_each_input_with_its_limit() {
    // Build the files - Purpose: A full three-way run
    let storage = storage_with(&[("c.yaml", "lr: 1\n"), ("r.json", "{\"lr\":1}"), ("run.log", "lr=1\n"), ("m.json", "{\"keys\":{\"lr\":\"lr=(\\\\S+)\"}}"), ("p.json", "{}")]);
    // Run the comparison - Purpose: Agreement
    let (code, output, _) = run(&storage, &["compare", "--declared", "c.yaml", "--resolved", "r.json", "--log", "run.log", "--key_map", "m.json", "--policy", "p.json"]);
    // Check success - Purpose: All agree
    assert_eq!((code, output.contains("\"verdict\": \"agree\"")), (0, true));
    // Check the conversation - Purpose: Rules first, then sources, with the right limits
    assert_eq!(*storage.calls.borrow(), ["read p.json 1048576", "read m.json 1048576", "read c.yaml 4194304", "read r.json 4194304", "read run.log 67108864"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the output location - Purpose: The report goes to storage and not to the screen
fn london_writes_the_report_to_the_output_location() {
    // Build the files - Purpose: A disagreement
    let storage = storage_with(&[("c.yaml", "lr: 1\n"), ("r.json", "{\"lr\":2}")]);
    // Run with an output location - Purpose: Write the report
    let (code, output, _) = run(&storage, &["compare", "--declared", "c.yaml", "--resolved", "r.json", "--output", "out.json"]);
    // Check the code and the silence - Purpose: A finding, nothing printed
    assert_eq!((code, output.as_str(), storage.calls.borrow().last().unwrap().as_str()), (1, "", "write out.json"));
    // Check the saved text - Purpose: The finding was written
    assert!(String::from_utf8(storage.written.borrow().clone()).unwrap().contains("declared_differs_from_resolved"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for unreadable input - Purpose: A read failure becomes exit code three
fn london_unreadable_input_exits_three() {
    // Run with a missing file - Purpose: The stand-in refuses
    let (code, output, errors) = run(&storage_with(&[]), &["compare", "--declared", "c.yaml", "--resolved", "r.json"]);
    // Check the error shape - Purpose: One JSON object on the error stream
    assert_eq!((code, output.as_str(), serde_json::from_str::<serde_json::Value>(&errors).unwrap()["error_kind"].as_str()), (3, "", Some("unreadable_input")));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for usage mistakes - Purpose: Wrong options are configuration errors before any read
fn london_usage_mistakes_exit_two_without_reading() {
    // List the wrong commands - Purpose: One rule per entry
    let cases: [&[&str]; 7] = [&["compare", "--declared", "c.yaml"], &["compare", "--declared", "c.yaml", "--log", "run.log"], &["compare", "--declared", "c.yaml", "--resolved", "r.json", "--key_map", "m.json"], &["compare", "--resolved", "r.json", "--log", "l", "--key_map", "m", "--read_keys", "k"], &["explain", "--key", "lr"], &["compare", "--unknown"], &[]];
    // Check every case - Purpose: Nothing is read for a wrong command
    for case in cases {
        // Make a fresh stand-in - Purpose: Count its calls
        let storage = storage_with(&[]);
        // Check the code and the calls - Purpose: Fail early
        assert_eq!((run(&storage, case).0, storage.calls.borrow().len()), (2, 0), "{case:?}");
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for help - Purpose: Asking for help is success
fn london_help_exits_zero() {
    // Ask for help - Purpose: Printed to the output stream
    let (code, output, _) = run(&storage_with(&[]), &["--help"]);
    // Check the result - Purpose: Both commands are listed
    assert_eq!((code, output.contains("compare") && output.contains("explain")), (0, true));
}
