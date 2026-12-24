// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the encoder trait - Purpose: Sign Azure look-alike requests
use base64::Engine;
// Import the hash - Purpose: The block of the signature
use sha2::{Digest, Sha256};
// Import the writer trait - Purpose: Feed bodies to curl
use std::io::Write;
// Import the process runner - Purpose: Run curl and the built program
use std::process::{Command, Stdio};

// Define the constant called AZURE_KEY - Purpose: The published public development key of the Azurite look-alike, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called enabled with a port - Purpose: Skip openly unless asked and reachable
fn enabled(port: u16) -> bool {
    // Read the switch - Purpose: A plain cargo test never uses the network
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Say when skipped - Purpose: A silent pass would mislead
    if !on { println!("SKIPPED: set EMULATOR_TESTS=1 to run against the local emulators"); return false; }
    // Require the emulator - Purpose: When asked for, an absent emulator is a failure
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "no emulator on port {port}");
    // Run the test - Purpose: All is ready
    true
}

// Define a function called http with a method, url, headers and body - Purpose: One small request to a local emulator
fn http(method: &str, url: &str, headers: &[String], body: &[u8]) -> (u16, String) {
    // Build the command - Purpose: Print the status code after the answer
    let mut command = Command::new("curl");
    // Add the fixed arguments - Purpose: Silent with a time limit
    command.args(["-s", "-m", "60", "-w", "\n%{http_code}", "-X", method]);
    // Add the headers - Purpose: Signatures and content types
    for header in headers { command.args(["-H", header]); }
    // Start curl - Purpose: The body comes from standard input
    let mut child = command.args(["--data-binary", "@-", url]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    // Send the body - Purpose: Then close the input
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Collect the answer - Purpose: Text is enough for this test
    let text = String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).to_string();
    // Split off the code - Purpose: It is the last line
    let (answer, code) = text.rsplit_once('\n').unwrap();
    // Return both - Purpose: Callers check the code
    (code.parse().unwrap(), answer.to_string())
}

// Define a function called azure with a method, a resource path, a query and a body - Purpose: Send one signed request to Azurite
fn azure(method: &str, path: &str, container_only: bool, body: &[u8]) -> (u16, String) {
    // Read the date - Purpose: The signature covers it
    let date = String::from_utf8(Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).output().unwrap().stdout).unwrap().trim().to_string();
    // Choose the extra headers - Purpose: A blob write names its type
    let blob_type = if !container_only && method == "PUT" { "x-ms-blob-type:BlockBlob\n" } else { "" };
    // Choose the length text - Purpose: An empty length is signed as empty
    let length = if body.is_empty() { String::new() } else { body.len().to_string() };
    // Choose the resource tail - Purpose: Container calls carry a query
    let tail = if container_only { "\nrestype:container" } else { "" };
    // Build the text to sign - Purpose: The shared key rule
    let text = format!("{method}\n\n\n{length}\n\napplication/octet-stream\n\n\n\n\n\n\n{blob_type}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{path}{tail}");
    // Decode and pad the key - Purpose: The signature works on a 64 byte block
    let mut key = base64::engine::general_purpose::STANDARD.decode(AZURE_KEY).unwrap();
    // Pad it - Purpose: One block
    key.resize(64, 0);
    // Hash the inner part - Purpose: First pass of the keyed hash
    let inner = Sha256::digest(key.iter().map(|byte| byte ^ 0x36).chain(text.bytes()).collect::<Vec<u8>>());
    // Hash the outer part - Purpose: Second pass of the keyed hash
    let outer = Sha256::digest(key.iter().map(|byte| byte ^ 0x5c).chain(inner.iter().copied()).collect::<Vec<u8>>());
    // Build the headers - Purpose: Date, version, type and signature
    let mut headers = vec![format!("x-ms-date: {date}"), "x-ms-version: 2021-08-06".into(), "Content-Type: application/octet-stream".into(), format!("Authorization: SharedKey devstoreaccount1:{}", base64::engine::general_purpose::STANDARD.encode(outer))];
    // Add the blob type header - Purpose: Required for blob writes
    if !blob_type.is_empty() { headers.push("x-ms-blob-type: BlockBlob".into()); }
    // Choose the query - Purpose: Container calls
    let query = if container_only { "?restype=container" } else { "" };
    // Send it - Purpose: Local only
    http(method, &format!("http://127.0.0.1:10000/devstoreaccount1/{path}{query}"), &headers, body)
}

// Define a function called amazon with a method and a resource - Purpose: A signed request made by curl itself, apart from the adapter under test
fn amazon(method: &str, resource: &str) -> (u16, String) {
    // Run curl with its Amazon signing and dummy credentials - Purpose: Moto keeps written objects private
    let result = Command::new("curl").args(["-s", "-m", "60", "-w", "\n%{http_code}", "--aws-sigv4", "aws:amz:us-east-1:s3", "--user", "dummy:dummy", "-H", "x-amz-content-sha256: UNSIGNED-PAYLOAD", "-X", method, &format!("http://127.0.0.1:5001/{resource}")]).output().unwrap();
    // Take the text - Purpose: Answer then code
    let text = String::from_utf8_lossy(&result.stdout).to_string();
    // Split off the code - Purpose: It is the last line
    let (answer, code) = text.rsplit_once('\n').unwrap();
    // Return both - Purpose: Callers check the code
    (code.parse().unwrap(), answer.to_string())
}

// Define a function called run with environment pairs and arguments - Purpose: Run the built program pointed at an emulator
fn run(environment: &[(&str, &str)], arguments: &[String]) -> (Option<i32>, String, String) {
    // Run the program - Purpose: The real command with real adapters
    let result = Command::new(env!("CARGO_BIN_EXE_effective_config_auditor")).args(arguments).envs(environment.iter().copied()).output().unwrap();
    // Return code and streams - Purpose: Checked by the caller
    (result.status.code(), String::from_utf8_lossy(&result.stdout).into(), String::from_utf8_lossy(&result.stderr).into())
}

// Define a function called arguments_for with a prefix and an optional output - Purpose: The same comparison on every platform
fn arguments_for(prefix: &str, output: Option<&str>) -> Vec<String> {
    // Build the inputs - Purpose: A disagreement
    let mut list = vec!["compare".to_string(), "--declared".into(), format!("{prefix}/c.yaml"), "--resolved".into(), format!("{prefix}/r.json")];
    // Add the output - Purpose: Only where writing works
    if let Some(target) = output { list.extend(["--output".to_string(), format!("{prefix}/{target}")]); }
    // Return the list - Purpose: Ready to run
    list
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for Amazon against moto - Purpose: Read and write through the real adapter
fn emulator_amazon() {
    // Skip unless asked - Purpose: Hermetic by default
    if !enabled(5001) { return; }
    // Name the bucket - Purpose: Unique to this tool and run
    let bucket = format!("effective-config-auditor-{}", std::process::id());
    // Create it - Purpose: The emulator accepts unsigned administration
    assert_eq!(http("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[], b"").0, 200);
    // Store the inputs - Purpose: Two files
    for (name, text) in [("c.yaml", "lr: 1\n"), ("r.json", "{\"lr\":2}")] { assert_eq!(http("PUT", &format!("http://127.0.0.1:5001/{bucket}/{name}"), &["Content-Type: application/octet-stream".into()], text.as_bytes()).0, 200); }
    // Point the program at the emulator - Purpose: Dummy credentials only
    let environment = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Run with a cloud output - Purpose: Read and write
    let (code, _, errors) = run(&environment, &arguments_for(&format!("s3://{bucket}"), Some("o.json")));
    // Read the report back - Purpose: A separate path from the adapter
    let (status, report) = amazon("GET", &format!("{bucket}/o.json"));
    // Remove everything - Purpose: Leave the shared emulator clean
    for name in ["c.yaml", "r.json", "o.json", ""] { amazon("DELETE", &format!("{bucket}/{name}")); }
    // Check the results - Purpose: Finding reported and saved
    assert_eq!((code, status, report.contains("declared_differs_from_resolved")), (Some(1), 200, true), "{errors}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for Azure against Azurite - Purpose: Read and write through the real adapter
fn emulator_azure() {
    // Skip unless asked - Purpose: Hermetic by default
    if !enabled(10000) { return; }
    // Name the container - Purpose: Unique to this tool and run
    let container = format!("effective-config-auditor-{}", std::process::id());
    // Create it - Purpose: A signed request
    assert_eq!(azure("PUT", &container, true, b"").0, 201);
    // Store the inputs - Purpose: Two files
    for (name, text) in [("c.yaml", "lr: 1\n"), ("r.json", "{\"lr\":2}")] { assert_eq!(azure("PUT", &format!("{container}/{name}"), false, text.as_bytes()).0, 201); }
    // Run with a cloud output - Purpose: Read and write
    let (code, _, errors) = run(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &arguments_for(&format!("abfss://{container}"), Some("o.json")));
    // Read the report back - Purpose: A separate path from the adapter
    let (status, report) = azure("GET", &format!("{container}/o.json"), false, b"");
    // Remove the container - Purpose: Leave the shared emulator clean
    azure("DELETE", &container, true, b"");
    // Check the results - Purpose: Finding reported and saved
    assert_eq!((code, status, report.contains("declared_differs_from_resolved")), (Some(1), 200, true), "{errors}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for Google against fake-gcs-server - Purpose: Reading works, and the known write limit is recorded
fn emulator_google_read() {
    // Skip unless asked - Purpose: Hermetic by default
    if !enabled(4443) { return; }
    // Name the bucket - Purpose: Unique to this tool and run
    let bucket = format!("effective-config-auditor-{}", std::process::id());
    // Create it - Purpose: The JSON interface
    assert_eq!(http("POST", "http://127.0.0.1:4443/storage/v1/b", &["content-type: application/json".into()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()).0, 200);
    // Store the inputs - Purpose: Through the JSON upload interface
    for (name, text) in [("c.yaml", "lr: 1\n"), ("r.json", "{\"lr\":2}")] { assert_eq!(http("POST", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}"), &["content-type: application/octet-stream".into()], text.as_bytes()).0, 200); }
    // Run reading from the emulator - Purpose: Report to standard output
    let (code, output, errors) = run(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &arguments_for(&format!("gs://{bucket}"), None));
    // Remove everything - Purpose: Leave the shared emulator clean
    for name in ["o/c.yaml", "o/r.json", ""] { http("DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/{name}"), &[], b""); }
    // Check the results - Purpose: The finding was read from cloud inputs
    assert_eq!((code, output.contains("declared_differs_from_resolved")), (Some(1), true), "{errors}");
}
