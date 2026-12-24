// Import the number rules - Purpose: Compare log text with numbers
use crate::number::{number_normalize, number_normalize_special};

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone, Copy, PartialEq)]
// Define the enumeration called ValueKind - Purpose: Name the types a setting can have
pub enum ValueKind {
    // Variant for text - Purpose: Words and quoted values
    Text,
    // Variant for numbers - Purpose: Compared by exact decimal value
    Number,
    // Variant for true and false - Purpose: Compared without regard to spelling
    Boolean,
    // Variant for the empty value - Purpose: null or None
    Null,
    // Variant for a list with no items - Purpose: Still a setting
    EmptyList,
    // Variant for a map with no members - Purpose: Still a setting
    EmptyMap,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the structure called Value - Purpose: One setting value
pub struct Value {
    // Field holding the type - Purpose: Between files the type must match
    pub kind: ValueKind,
    // Field holding the text as written - Purpose: Shown to the reader
    pub text: String,
    // Field holding the canonical form - Purpose: Used for equality
    pub canonical: String,
}

// Define the methods of Value - Purpose: Build and name values
impl Value {
    // Define a function called new with a type, a text and a canonical form - Purpose: One constructor for every reader
    pub fn new(kind: ValueKind, text: &str, canonical: &str) -> Value {
        // Return the value - Purpose: Own both texts
        Value { kind, text: text.to_string(), canonical: canonical.to_string() }
    }
    // Define a function called type_name - Purpose: Name the type in reports
    pub fn type_name(&self) -> &'static str {
        // Choose by kind - Purpose: Stable whole words
        match self.kind { ValueKind::Text => "text", ValueKind::Number => "number", ValueKind::Boolean => "boolean", ValueKind::Null => "null", ValueKind::EmptyList => "empty_list", ValueKind::EmptyMap => "empty_map" }
    }
}

// Define a function called value_equal with two values - Purpose: Equality between configuration files
pub fn value_equal(left: &Value, right: &Value) -> bool {
    // Require the same type and canonical form - Purpose: Text and number differ
    left.kind == right.kind && left.canonical == right.canonical
}

// Define a function called value_strip_quotes with a text - Purpose: Logs often quote text values
pub fn value_strip_quotes(text: &str) -> &str {
    // Remove outer white space - Purpose: Patterns may capture it
    let trimmed = text.trim();
    // Loop block: try both quote marks - Purpose: Remove one matching pair only
    for quote in ['"', '\''] {
        // Return the inside of a quoted text - Purpose: The quotes are not part of the value
        if let Some(inner) = trimmed.strip_prefix(quote).and_then(|rest| rest.strip_suffix(quote)) { return inner; }
    }
    // Return the trimmed text - Purpose: It was not quoted
    trimmed
}

// Define a function called value_log_canonical with a log text - Purpose: Tell whether two log values are the same
pub fn value_log_canonical(text: &str) -> String {
    // Remove quotes - Purpose: Quoting is formatting
    let plain = value_strip_quotes(text);
    // Conditional block: a number - Purpose: Compare by exact value
    if let Some(number) = number_normalize(plain).or_else(|| number_normalize_special(plain)) { return format!("number {number}"); }
    // Choose by word - Purpose: Booleans and empty values have several spellings
    match plain { "true" | "True" | "TRUE" => "boolean true".to_string(), "false" | "False" | "FALSE" => "boolean false".to_string(), "null" | "Null" | "NULL" | "None" | "~" | "nil" => "null".to_string(), _ => format!("text {plain}") }
}

// Define a function called value_matches_log with a reference value and a log text - Purpose: Read untyped log text by the type of the value it is compared with
pub fn value_matches_log(reference: &Value, text: &str) -> bool {
    // Choose by the reference type - Purpose: Each type has its own reading
    match reference.kind {
        // Numbers - Purpose: Exact decimal value
        ValueKind::Number => value_log_canonical(text) == format!("number {}", reference.canonical),
        // Booleans - Purpose: Any usual spelling
        ValueKind::Boolean => value_log_canonical(text) == format!("boolean {}", reference.canonical),
        // Empty values - Purpose: null or None
        ValueKind::Null => value_log_canonical(text) == "null",
        // Text and empty containers - Purpose: The same characters
        ValueKind::Text | ValueKind::EmptyList | ValueKind::EmptyMap => value_strip_quotes(text) == reference.canonical,
    }
}
