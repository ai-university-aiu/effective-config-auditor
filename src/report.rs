// Import the writing trait - Purpose: Reports are JSON
use serde::Serialize;

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Serialize, Debug, Clone)]
// Define the structure called Shown - Purpose: One value as it appears in a report
pub struct Shown {
    // Field holding the value as written - Purpose: Or the word masked
    pub value: String,
    // Field holding the type name - Purpose: Log values are log_text
    pub value_type: String,
    // Field holding the file - Purpose: Where the value is
    pub location: String,
    // Field holding the line - Purpose: Where in the file
    pub line: usize,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Serialize, Debug, Clone)]
// Define the structure called Finding - Purpose: One thing to tell the reader about one key
pub struct Finding {
    // Field holding the dotted key - Purpose: Which setting
    pub key: String,
    // Field holding the kind - Purpose: Which rule
    pub kind: String,
    // Field holding the explanation - Purpose: Plain words with no values in them
    pub message: String,
    // Field holding the declared value - Purpose: When there is one
    pub declared: Option<Shown>,
    // Field holding the resolved value - Purpose: When there is one
    pub resolved: Option<Shown>,
    // Field holding the observed values - Purpose: From the log
    pub observed: Vec<Shown>,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Serialize, Debug, Clone)]
// Define the structure called Sources - Purpose: Name the files that were compared
pub struct Sources {
    // Field holding the declared files - Purpose: In the order given
    pub declared: Vec<String>,
    // Field holding the resolved dump - Purpose: Optional
    pub resolved: Option<String>,
    // Field holding the run log - Purpose: Optional
    pub log: Option<String>,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Serialize, Debug)]
// Define the structure called Report - Purpose: The result of compare
pub struct Report {
    // Field holding the schema version - Purpose: Readers know the shape
    pub schema_version: String,
    // Field holding the tool name - Purpose: Provenance
    pub tool: String,
    // Field holding the tool version - Purpose: Provenance
    pub tool_version: String,
    // Field holding agree or disagree - Purpose: The gate
    pub verdict: String,
    // Field holding the sources - Purpose: What was compared
    pub sources: Sources,
    // Field holding the number of keys compared across at least two sources - Purpose: Shows the reach of the verdict
    pub keys_compared: usize,
    // Field holding the number of keys found in the log - Purpose: Shows how much the log confirmed
    pub keys_checked_in_log: usize,
    // Field holding the findings - Purpose: Failures
    pub findings: Vec<Finding>,
    // Field holding the notes - Purpose: Information that does not fail
    pub notes: Vec<Finding>,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Serialize, Debug)]
// Define the structure called Explanation - Purpose: The result of explain
pub struct Explanation {
    // Field holding the schema version - Purpose: Readers know the shape
    pub schema_version: String,
    // Field holding the tool name - Purpose: Provenance
    pub tool: String,
    // Field holding the tool version - Purpose: Provenance
    pub tool_version: String,
    // Field holding agree or disagree - Purpose: For this key only
    pub verdict: String,
    // Field holding the key - Purpose: The one explained
    pub key: String,
    // Field holding the sources - Purpose: What was read
    pub sources: Sources,
    // Field holding every declared occurrence - Purpose: Show what was overridden
    pub declared_occurrences: Vec<Shown>,
    // Field holding the resolved value - Purpose: Optional
    pub resolved: Option<Shown>,
    // Field holding the observed values - Purpose: From the log
    pub observed: Vec<Shown>,
    // Field holding line numbers that name the key - Purpose: Help the user write a pattern
    pub log_mentions: Vec<usize>,
    // Field holding the findings of this key - Purpose: Failures
    pub findings: Vec<Finding>,
    // Field holding the notes of this key - Purpose: Information
    pub notes: Vec<Finding>,
}
