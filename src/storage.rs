// Import the error helper - Purpose: Storage failures are unreadable input
use crate::error_model::{error_model_input, Outcome};
// Import the reading trait - Purpose: Read with a limit
use std::io::Read;

// Define the trait called Storage - Purpose: The only two things the core asks of any platform
pub trait Storage {
    // Define reading with a size limit - Purpose: Oversized inputs are refused
    fn storage_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>>;
    // Define writing - Purpose: Save a report
    fn storage_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the structure called LocalStorage - Purpose: Plain files on the user's machine
pub struct LocalStorage;

// Implement the storage trait - Purpose: The open source path
impl Storage for LocalStorage {
    // Define reading - Purpose: Never read more than the limit
    fn storage_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Refuse cloud addresses - Purpose: This build or this adapter cannot reach them
        if location.contains("://") { return Err(error_model_input(&format!("{location} is a cloud or web address; cloud addresses need a build with the cargo feature cloud_storage"))); }
        // Open the file - Purpose: A missing file is unreadable input
        let file = std::fs::File::open(location).map_err(|error| error_model_input(&format!("cannot open {location}: {error}")))?;
        // Create the buffer - Purpose: Filled by the read
        let mut bytes = Vec::new();
        // Read at most one byte past the limit - Purpose: Detect oversize without reading everything
        file.take(limit + 1).read_to_end(&mut bytes).map_err(|error| error_model_input(&format!("cannot read {location}: {error}")))?;
        // Refuse oversize - Purpose: The limit is part of the contract
        if bytes.len() as u64 > limit { return Err(error_model_input(&format!("{location} is larger than the limit of {limit} bytes"))); }
        // Return the bytes - Purpose: Done
        Ok(bytes)
    }
    // Define writing - Purpose: Save the report
    fn storage_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses - Purpose: Same reason as reading
        if location.contains("://") { return Err(error_model_input(&format!("{location} is a cloud or web address; cloud addresses need a build with the cargo feature cloud_storage"))); }
        // Write the file - Purpose: Report failures plainly
        std::fs::write(location, bytes).map_err(|error| error_model_input(&format!("cannot write {location}: {error}")))
    }
}
