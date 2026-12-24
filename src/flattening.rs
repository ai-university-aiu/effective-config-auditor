// Import the error helpers - Purpose: Ambiguous files are configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the value types - Purpose: Leaves of the tree
use crate::value::{Value, ValueKind};
// Import the ordered map and the set - Purpose: Stable order and repeat detection
use std::collections::{BTreeMap, HashSet};

// Define the constant called DEEPEST_NESTING - Purpose: Bound the recursion of every reader
pub const DEEPEST_NESTING: usize = 64;

// Define the constant called MOST_KEYS - Purpose: Bound the size of one flat document
pub const MOST_KEYS: usize = 50_000;

// Define the constant called LONGEST_KEY - Purpose: Every member repeats its whole path, so paths are bounded
const LONGEST_KEY: usize = 1000;

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the structure called Node - Purpose: One tree shape shared by the three readers
pub struct Node {
    // Field holding the line number - Purpose: Findings name lines
    pub line: usize,
    // Field holding the content - Purpose: A map, a list or a value
    pub content: Content,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the enumeration called Content - Purpose: The three shapes of a node
pub enum Content {
    // Variant for a map - Purpose: A list of pairs keeps repeats visible
    Map(Vec<(String, Node)>),
    // Variant for a list - Purpose: Items keep their order
    List(Vec<Node>),
    // Variant for a single value - Purpose: A leaf
    Scalar(Value),
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the structure called Entry - Purpose: One flattened setting
pub struct Entry {
    // Field holding the value - Purpose: Compared and shown
    pub value: Value,
    // Field holding the line number - Purpose: Shown
    pub line: usize,
}

// Define the type called FlatDocument - Purpose: Dotted keys in stable order
pub type FlatDocument = BTreeMap<String, Entry>;

// Define a function called flattening_flatten with a top node - Purpose: Turn a tree into dotted keys
pub fn flattening_flatten(top: &Node) -> Outcome<FlatDocument> {
    // Create the result - Purpose: Filled by the walk
    let mut document = FlatDocument::new();
    // Choose by the shape of the top - Purpose: A configuration is a map of names
    match &top.content {
        // A map is walked - Purpose: The usual case
        Content::Map(members) => flattening_add_members(&mut document, "", members, 0)?,
        // An empty document has no settings - Purpose: An empty file is allowed
        Content::Scalar(value) if value.kind == ValueKind::Null => {}
        // Anything else is refused - Purpose: Keys are needed
        _ => return Err(error_model_configuration("the top of a configuration must be a map of names to values")),
    }
    // Return the flat document - Purpose: Ready to compare
    Ok(document)
}

// Define a function called flattening_add_members with a document, a path, members and a depth - Purpose: Walk one map
fn flattening_add_members(document: &mut FlatDocument, path: &str, members: &[(String, Node)], depth: usize) -> Outcome<()> {
    // Track the names of this map - Purpose: A repeated name is ambiguous
    let mut seen = HashSet::new();
    // Loop block: for each member - Purpose: Extend the path by its name
    for (name, node) in members {
        // Refuse a repeated name - Purpose: Only one of the two would apply and the tool will not guess
        if !seen.insert(name.as_str()) { return Err(error_model_configuration(&format!("the key {name:?} is repeated at line {}", node.line))); }
        // Build the child path - Purpose: Levels are joined by dots
        let child = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
        // Add the child - Purpose: Recurse or store
        flattening_add(document, child, node, depth + 1)?;
    }
    // Report success - Purpose: The map was walked
    Ok(())
}

// Define a function called flattening_add with a document, a path, a node and a depth - Purpose: Store a leaf or walk a container
fn flattening_add(document: &mut FlatDocument, path: String, node: &Node, depth: usize) -> Outcome<()> {
    // Refuse very deep trees - Purpose: Protect the stack
    if depth > DEEPEST_NESTING { return Err(error_model_configuration("the configuration is nested too deeply")); }
    // Refuse very long paths - Purpose: A long name over many members would exhaust memory
    if path.len() > LONGEST_KEY { return Err(error_model_configuration(&format!("a key at line {} is longer than {LONGEST_KEY} bytes", node.line))); }
    // Choose by shape - Purpose: Containers with members are walked
    let value = match &node.content {
        // A map with members - Purpose: Walk it
        Content::Map(members) if !members.is_empty() => return flattening_add_members(document, &path, members, depth),
        // A list with items - Purpose: Number each item in brackets
        Content::List(items) if !items.is_empty() => {
            // Loop block: for each item - Purpose: Walk it under its position
            for (position, item) in items.iter().enumerate() { flattening_add(document, format!("{path}[{position}]"), item, depth + 1)?; }
            // Finish this list - Purpose: Nothing is stored for the list itself
            return Ok(());
        }
        // An empty map - Purpose: Keep it as a setting
        Content::Map(_) => Value::new(ValueKind::EmptyMap, "{}", "{}"),
        // An empty list - Purpose: Keep it as a setting
        Content::List(_) => Value::new(ValueKind::EmptyList, "[]", "[]"),
        // A value - Purpose: Store it
        Content::Scalar(value) => value.clone(),
    };
    // Refuse very large documents - Purpose: Bound memory
    if document.len() >= MOST_KEYS { return Err(error_model_configuration("the configuration has too many keys")); }
    // Store and refuse a collision - Purpose: A dotted name and a nested path must not mean the same key
    if document.insert(path.clone(), Entry { value, line: node.line }).is_some() { return Err(error_model_configuration(&format!("the key {path:?} is ambiguous: it is written both as a dotted name and as a nested path, again at line {}", node.line))); }
    // Report success - Purpose: The leaf was stored
    Ok(())
}
