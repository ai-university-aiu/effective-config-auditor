// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the cloud adapter - Purpose: The code under test
use effective_config_auditor::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the command line - Purpose: Run whole commands over the adapter
use effective_config_auditor::command_line::command_line_execute;
// Import the error kinds - Purpose: Check failures
use effective_config_auditor::error_model::{ErrorKind, Outcome};
// Import the location parser - Purpose: Check the address forms
use effective_config_auditor::location::{location_parse, Location, ParsedLocation, Platform};
// Import the storage trait - Purpose: The boundary the core uses
use effective_config_auditor::storage::Storage;
// Import the store pieces - Purpose: An in-memory store stands in for every cloud
use object_store::{memory::InMemory, ObjectStore};
// Import the shared pointer - Purpose: One store shared by test and adapter
use std::sync::Arc;

// Define the structure called MemoryFactory - Purpose: Hand out one in-memory store
struct MemoryFactory(Arc<InMemory>);

// Implement the factory - Purpose: Replace the real platforms
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: Same store for every container
    fn cloud_storage_open_store(&self, _location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Define a function called adapter - Purpose: Build the adapter over a fresh store
fn adapter() -> CloudStorage { CloudStorage::new(Box::new(MemoryFactory(Arc::new(InMemory::new())))).unwrap() }

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the address forms - Purpose: All four forms are understood
fn locations_of_every_platform_parse() {
    // Parse the Google form - Purpose: gs
    let google = location_parse("gs://bucket/a/b.yaml").unwrap();
    // Check it - Purpose: Container and path
    assert_eq!(google, Location::Cloud(ParsedLocation { platform: Platform::Google, container: "bucket".into(), account: None, path: "a/b.yaml".into() }));
    // Check the Azure long form - Purpose: The account is read from the host
    assert_eq!(location_parse("abfss://box@acct.dfs.core.windows.net/a.log").unwrap(), Location::Cloud(ParsedLocation { platform: Platform::Azure, container: "box".into(), account: Some("acct".into()), path: "a.log".into() }));
    // Check the Amazon form and a local path - Purpose: s3 and plain files
    assert!(matches!(location_parse("s3://b/k.json").unwrap(), Location::Cloud(_)) && location_parse("dir/file.json").unwrap() == Location::Local("dir/file.json".into()));
    // Check the refusals - Purpose: Unknown schemes, missing paths and dot segments
    assert!(["ftp://a/b", "s3://bucket", "gs:///x", "s3://b/a/../c", "s3://b//c"].iter().all(|text| location_parse(text).unwrap_err().kind == ErrorKind::Input));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for reading and writing - Purpose: Bytes survive and limits hold
fn cloud_read_write_and_limit() {
    // Build the adapter - Purpose: One store
    let storage = adapter();
    // Write an object - Purpose: Through the adapter
    storage.storage_write("s3://b/out/report.json", b"12345").unwrap();
    // Read it back - Purpose: Same bytes
    assert_eq!(storage.storage_read("s3://b/out/report.json", 5).unwrap(), b"12345");
    // Check the limit - Purpose: Too large is unreadable input
    assert_eq!(storage.storage_read("s3://b/out/report.json", 4).unwrap_err().kind, ErrorKind::Input);
    // Check a missing object - Purpose: Also unreadable input
    assert_eq!(storage.storage_read("s3://b/absent", 4).unwrap_err().kind, ErrorKind::Input);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for a whole command - Purpose: Cloud inputs and a cloud output work end to end
fn cloud_command_end_to_end() {
    // Build the adapter - Purpose: One store
    let storage = adapter();
    // Put the declared file - Purpose: Input one
    storage.storage_write("gs://b/c.yaml", b"lr: 1\n").unwrap();
    // Put the resolved file - Purpose: Input two
    storage.storage_write("gs://b/r.json", b"{\"lr\":2}").unwrap();
    // Build the command - Purpose: Every location is a cloud address
    let arguments: Vec<String> = ["x", "compare", "--declared", "gs://b/c.yaml", "--resolved", "gs://b/r.json", "--output", "gs://b/o.json"].iter().map(|text| text.to_string()).collect();
    // Run it - Purpose: A disagreement
    assert_eq!(command_line_execute(&arguments, &storage, &mut Vec::new(), &mut Vec::new()), 1);
    // Check the report - Purpose: It names the location
    assert!(String::from_utf8(storage.storage_read("gs://b/o.json", 100_000).unwrap()).unwrap().contains("gs://b/c.yaml"));
}
