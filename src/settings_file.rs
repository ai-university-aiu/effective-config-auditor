// Import the error helper - Purpose: Unknown formats are configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the flattener - Purpose: Every format ends as dotted keys
use crate::flattening::{flattening_flatten, FlatDocument};
// Import the three readers - Purpose: One per format
use crate::{json_reader::json_reader_read, toml_reader::toml_reader_read, yaml_reader::yaml_reader_read};

// Define a function called settings_file_read with a name and bytes - Purpose: Read one configuration file of any format
pub fn settings_file_read(name: &str, bytes: &[u8]) -> Outcome<FlatDocument> {
    // Require UTF-8 text - Purpose: All three formats demand it
    let text = std::str::from_utf8(bytes).map_err(|_| error_model_configuration(&format!("{name} is not UTF-8 text")))?;
    // Drop a byte order mark - Purpose: Some editors add one
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Lower the name - Purpose: Endings are matched without regard to case
    let lower = name.to_ascii_lowercase();
    // Choose the reader by the name ending - Purpose: No guessing from content
    let tree = if lower.ends_with(".json") { json_reader_read(text) } else if lower.ends_with(".yaml") || lower.ends_with(".yml") { yaml_reader_read(text) } else if lower.ends_with(".toml") { toml_reader_read(text) } else { Err(error_model_configuration("the name must end in .yaml, .yml, .json or .toml")) };
    // Flatten and name the file in any error - Purpose: The user learns which file to repair
    tree.and_then(|node| flattening_flatten(&node)).map_err(|error| error_model_configuration(&format!("{name}: {}", error.message)))
}
