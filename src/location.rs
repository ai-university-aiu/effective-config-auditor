// Import the error helper - Purpose: Bad addresses are unreadable locations
use crate::error_model::{error_model_input, Outcome};

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, PartialEq, Clone, Copy)]
// Define the enumeration called Platform - Purpose: The three cloud address families
pub enum Platform {
    // Variant for Google Cloud Storage - Purpose: gs addresses
    Google,
    // Variant for Amazon Simple Storage Service - Purpose: s3 addresses
    Amazon,
    // Variant for Azure storage - Purpose: abfss addresses
    Azure,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, PartialEq, Clone)]
// Define the structure called ParsedLocation - Purpose: The parts of one cloud address
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Chooses the adapter
    pub platform: Platform,
    // Field holding the bucket or container - Purpose: Chooses the store
    pub container: String,
    // Field holding the Azure account when the address names one - Purpose: The long form carries it
    pub account: Option<String>,
    // Field holding the object path - Purpose: The object to read or write
    pub path: String,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, PartialEq)]
// Define the enumeration called Location - Purpose: A local file or a cloud object
pub enum Location {
    // Variant for a plain path - Purpose: Local files
    Local(String),
    // Variant for a cloud address - Purpose: Read through an adapter
    Cloud(ParsedLocation),
}

// Define a function called location_parse with a text - Purpose: Understand every supported address form
pub fn location_parse(text: &str) -> Outcome<Location> {
    // Conditional block: no scheme - Purpose: A plain local path
    let Some((scheme, rest)) = text.split_once("://") else { return Ok(Location::Local(text.to_string())) };
    // Choose the platform - Purpose: Unknown schemes are refused
    let platform = match scheme { "gs" => Platform::Google, "s3" => Platform::Amazon, "abfss" => Platform::Azure, _ => return Err(error_model_input(&format!("{text} uses an unsupported address form"))) };
    // Split the container from the path - Purpose: Both are required
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Read the Azure long form - Purpose: container@account.dfs.core.windows.net
    let (container, account) = match authority.split_once('@') { Some((container, host)) if platform == Platform::Azure => (container, host.strip_suffix(".dfs.core.windows.net").filter(|name| !name.is_empty())), _ => (authority, None) };
    // Refuse a host that is not a data lake host - Purpose: No guessing
    if authority.contains('@') && account.is_none() { return Err(error_model_input(&format!("{text} has an unsupported host"))); }
    // Refuse empty or dotted pieces - Purpose: A path must name exactly one object
    if container.is_empty() || path.split('/').any(|piece| piece.is_empty() || piece == "." || piece == "..") { return Err(error_model_input(&format!("{text} is not a complete object address"))); }
    // Return the parts - Purpose: Done
    Ok(Location::Cloud(ParsedLocation { platform, container: container.to_string(), account: account.map(str::to_string), path: path.to_string() }))
}
