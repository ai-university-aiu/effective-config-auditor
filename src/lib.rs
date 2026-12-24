// Build the cloud adapter only with its feature - Purpose: The default build has no cloud code
#[cfg(feature = "cloud_storage")]
// Declare the module cloud_storage - Purpose: One concern per file
pub mod cloud_storage;
// Declare the module command_line - Purpose: One concern per file
pub mod command_line;
// Declare the module comparison - Purpose: One concern per file
pub mod comparison;
// Declare the module error_model - Purpose: One concern per file
pub mod error_model;
// Declare the module explanation - Purpose: One concern per file
pub mod explanation;
// Declare the module flattening - Purpose: One concern per file
pub mod flattening;
// Declare the module json_reader - Purpose: One concern per file
pub mod json_reader;
// Declare the module location - Purpose: One concern per file
pub mod location;
// Declare the module log_reader - Purpose: One concern per file
pub mod log_reader;
// Declare the module mask - Purpose: One concern per file
pub mod mask;
// Declare the module number - Purpose: One concern per file
pub mod number;
// Declare the module report - Purpose: One concern per file
pub mod report;
// Declare the module settings - Purpose: One concern per file
pub mod settings;
// Declare the module settings_file - Purpose: One concern per file
pub mod settings_file;
// Declare the module storage - Purpose: One concern per file
pub mod storage;
// Declare the module toml_reader - Purpose: One concern per file
pub mod toml_reader;
// Declare the module value - Purpose: One concern per file
pub mod value;
// Declare the module yaml_reader - Purpose: One concern per file
pub mod yaml_reader;
