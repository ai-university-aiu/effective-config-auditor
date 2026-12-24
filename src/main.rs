// Import the command line door - Purpose: All behaviour lives in the library
use effective_config_auditor::command_line::{command_line_execute, command_line_report_error};
// Import the error helper - Purpose: A panic is an internal error
use effective_config_auditor::error_model::{error_model_internal, Outcome};
// Import the storage trait - Purpose: Choose the adapter
use effective_config_auditor::storage::Storage;

// Include the next function only without the cloud feature - Purpose: The default build reads local files only
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_storage - Purpose: Plain files
fn main_storage() -> Outcome<Box<dyn Storage>> { Ok(Box::new(effective_config_auditor::storage::LocalStorage)) }

// Include the next function only with the cloud feature - Purpose: Cloud addresses are added to local files
#[cfg(feature = "cloud_storage")]
// Define a function called main_storage - Purpose: The cloud adapter with the real platforms
fn main_storage() -> Outcome<Box<dyn Storage>> { Ok(Box::new(effective_config_auditor::cloud_storage::CloudStorage::new(Box::new(effective_config_auditor::cloud_storage::PlatformStores))?)) }

// Define the main function - Purpose: Run one command and exit with its code
fn main() {
    // Collect the arguments - Purpose: Bytes that are not text are replaced and then fail as unknown names
    let arguments: Vec<String> = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Run and catch any panic - Purpose: A fault must give exit code four
    let code = std::panic::catch_unwind(|| match main_storage() { Ok(storage) => command_line_execute(&arguments, storage.as_ref(), &mut std::io::stdout(), &mut std::io::stderr()), Err(error) => command_line_report_error(&error, &mut std::io::stderr()) });
    // Exit with the code - Purpose: The contract
    std::process::exit(code.unwrap_or_else(|_| command_line_report_error(&error_model_internal("the program failed unexpectedly"), &mut std::io::stderr())));
}
