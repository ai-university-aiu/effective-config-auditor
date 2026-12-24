// Import the error helper - Purpose: Bad rules are configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the strict JSON reader - Purpose: Refuse repeated keys
use crate::{flattening::flattening_flatten, json_reader::json_reader_read};
// Import the pattern type - Purpose: Log patterns
use regex::{Regex, RegexBuilder};
// Import the reading trait - Purpose: Typed rules
use serde::{de::DeserializeOwned, Deserialize};
// Import the ordered map - Purpose: Stable order
use std::collections::BTreeMap;

// Define the constant called MOST_PATTERNS - Purpose: Bound the work per log line
const MOST_PATTERNS: usize = 200;

// Define the structure called KeyMapFile - Purpose: The key map as written
#[derive(Deserialize)]
// Refuse unknown fields - Purpose: A misspelled name must not be silently ignored
#[serde(deny_unknown_fields)]
// Define the type KeyMapFile - Purpose: Hold related data under one name
struct KeyMapFile {
    // Field holding the schema version - Purpose: Only version 1 exists
    schema_version: Option<String>,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding key and pattern pairs - Purpose: What to read from the log
    keys: BTreeMap<String, String>,
    // Field holding the optional run identifier - Purpose: Detect a stale log
    run_identifier: Option<RunIdentifierFile>,
}

// Define the structure called RunIdentifierFile - Purpose: The run identifier as written
#[derive(Deserialize)]
// Refuse unknown fields - Purpose: A misspelled name must not be silently ignored
#[serde(deny_unknown_fields)]
// Define the type RunIdentifierFile - Purpose: Hold related data under one name
struct RunIdentifierFile {
    // Field holding the settings key - Purpose: Where the expected identifier is
    key: String,
    // Field holding the pattern - Purpose: Where the log prints it
    pattern: String,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug)]
// Define the structure called KeyMap - Purpose: Compiled patterns
pub struct KeyMap {
    // Field holding key and pattern pairs - Purpose: Applied to every log line
    pub keys: BTreeMap<String, Regex>,
    // Field holding the run identifier key and pattern - Purpose: Optional stale log check
    pub run_identifier: Option<(String, Regex)>,
}

// Define the enumeration called Strictness - Purpose: Whether a situation fails or is only noted
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Default)]
// Read the names in snake case - Purpose: Match the written form of the files
#[serde(rename_all = "snake_case")]
// Define the type Strictness - Purpose: Hold related data under one name
pub enum Strictness {
    // Mark the default variant - Purpose: Used when the file says nothing
    #[default]
    // Variant for failing - Purpose: A finding
    Finding,
    // Variant for noting - Purpose: Visible and passing
    Note,
}

// Define the enumeration called LogOccurrence - Purpose: Which log matches count
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Default)]
// Read the names in snake case - Purpose: Match the written form of the files
#[serde(rename_all = "snake_case")]
// Define the type LogOccurrence - Purpose: Hold related data under one name
pub enum LogOccurrence {
    // Mark the default variant - Purpose: Used when the file says nothing
    #[default]
    // Variant for every match - Purpose: Changing values are reported
    All,
    // Variant for the first match - Purpose: The starting value
    First,
    // Variant for the last match - Purpose: The final value
    Last,
}

// Define the function called policy_note - Purpose: Resolved only keys are notes by default
fn policy_note() -> Strictness { Strictness::Note }

// Define the function called policy_true - Purpose: Secret masking is on by default
fn policy_true() -> bool { true }

// Define the structure called Policy - Purpose: The user's choices
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: A misspelled name must not be silently ignored
#[serde(deny_unknown_fields)]
// Define the type Policy - Purpose: Hold related data under one name
pub struct Policy {
    // Field holding the schema version - Purpose: Only version 1 exists
    pub schema_version: Option<String>,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding ignored key patterns - Purpose: Keys left out entirely
    pub ignore_keys: Vec<String>,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding expected override patterns - Purpose: Declared and resolved may differ
    pub allowed_overrides: Vec<String>,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding extra masked key patterns - Purpose: Values never shown
    pub mask_keys: Vec<String>,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default = "policy_true")]
    // Field holding the secret masking switch - Purpose: On by default
    pub mask_secrets: bool,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding the unobserved rule - Purpose: Fails by default
    pub unobserved: Strictness,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default = "policy_note")]
    // Field holding the resolved only rule - Purpose: Noted by default
    pub resolved_only: Strictness,
    // Give an absent field its default - Purpose: Every field is optional
    #[serde(default)]
    // Field holding the log occurrence rule - Purpose: Every match by default
    pub log_occurrence: LogOccurrence,
}

// Define a function called settings_typed with bytes and a name - Purpose: Read a rules file strictly
fn settings_typed<T: DeserializeOwned>(bytes: &[u8], name: &str) -> Outcome<T> {
    // Require text - Purpose: JSON is UTF-8
    let text = std::str::from_utf8(bytes).map_err(|_| error_model_configuration(&format!("the {name} is not UTF-8 text")))?;
    // Check the structure and repeated keys - Purpose: A repeated rule would be silently lost
    json_reader_read(text).and_then(|node| match node.content { crate::flattening::Content::List(_) => Ok(Default::default()), _ => flattening_flatten(&node) }).map_err(|error| error_model_configuration(&format!("the {name}: {}", error.message)))?;
    // Read the typed form - Purpose: Unknown fields are refused
    serde_json::from_str(text).map_err(|error| error_model_configuration(&format!("the {name} does not match its schema: {error}")))
}

// Define a function called settings_check_version with a version and a name - Purpose: Refuse future formats
fn settings_check_version(version: &Option<String>, name: &str) -> Outcome<()> {
    // Accept absence or version 1 - Purpose: Anything else may mean something this program does not know
    match version.as_deref() { None | Some("1") => Ok(()), Some(_) => Err(error_model_configuration(&format!("the {name} has an unknown schema_version"))) }
}

// Define a function called settings_compile with a key and a pattern - Purpose: Compile one pattern with exactly one capture group
fn settings_compile(key: &str, pattern: &str) -> Outcome<Regex> {
    // Compile with a size limit - Purpose: A huge pattern cannot exhaust memory
    let compiled = RegexBuilder::new(pattern).size_limit(1 << 20).build().map_err(|_| error_model_configuration(&format!("the pattern for {key:?} is not a valid regular expression")))?;
    // Require one group - Purpose: The group marks the value
    if compiled.captures_len() != 2 { return Err(error_model_configuration(&format!("the pattern for {key:?} must have exactly one capture group"))); }
    // Return the pattern - Purpose: Ready to use
    Ok(compiled)
}

// Define a function called settings_parse_key_map with bytes - Purpose: Read the key map
pub fn settings_parse_key_map(bytes: &[u8]) -> Outcome<KeyMap> {
    // Read the file form - Purpose: Strictly
    let file: KeyMapFile = settings_typed(bytes, "key map")?;
    // Check the version - Purpose: Known formats only
    settings_check_version(&file.schema_version, "key map")?;
    // Require something to check - Purpose: An empty map would check nothing while looking successful
    if file.keys.is_empty() && file.run_identifier.is_none() { return Err(error_model_configuration("the key map names no key")); }
    // Bound the pattern count - Purpose: Limit the work
    if file.keys.len() > MOST_PATTERNS { return Err(error_model_configuration("the key map has too many keys")); }
    // Compile each pattern - Purpose: Fail before reading the log
    let keys = file.keys.iter().map(|(key, pattern)| Ok((key.clone(), settings_compile(key, pattern)?))).collect::<Outcome<_>>()?;
    // Compile the run identifier - Purpose: Same rules
    let run_identifier = match file.run_identifier { Some(found) => Some((found.key.clone(), settings_compile(&found.key, &found.pattern)?)), None => None };
    // Return the map - Purpose: Done
    Ok(KeyMap { keys, run_identifier })
}

// Define a function called settings_parse_policy with bytes - Purpose: Read the policy
pub fn settings_parse_policy(bytes: &[u8]) -> Outcome<Policy> {
    // Read the policy - Purpose: Strictly
    let policy: Policy = settings_typed(bytes, "policy")?;
    // Check the version - Purpose: Known formats only
    settings_check_version(&policy.schema_version, "policy")?;
    // Return the policy - Purpose: Done
    Ok(policy)
}

// Define a function called settings_parse_read_keys with bytes - Purpose: Read the list of keys the job says it read
pub fn settings_parse_read_keys(bytes: &[u8]) -> Outcome<Vec<String>> {
    // Read a list of texts - Purpose: The whole file is the list
    settings_typed(bytes, "read keys file")
}

// Define a function called settings_glob_matches with a pattern and a text - Purpose: A star matches any run of characters
pub fn settings_glob_matches(pattern: &str, text: &str) -> bool {
    // Split the pattern at stars - Purpose: The pieces must appear in order
    let pieces: Vec<&str> = pattern.split('*').collect();
    // Conditional block: no star - Purpose: Exact match
    if pieces.len() == 1 { return pattern == text; }
    // Require the first and last pieces at the ends - Purpose: They are anchored
    let Some(mut rest) = text.strip_prefix(pieces[0]).and_then(|found| found.strip_suffix(pieces[pieces.len() - 1])) else { return false };
    // Loop block: find each middle piece in order - Purpose: Earliest match leaves the most room
    for piece in &pieces[1..pieces.len() - 1] {
        // Advance past the piece or fail - Purpose: Every piece is required
        match rest.find(piece) { Some(position) => rest = &rest[position + piece.len()..], None => return false }
    }
    // Every piece was found - Purpose: A match
    true
}
