// Import the error helper - Purpose: Bad YAML is a configuration error
use crate::error_model::{error_model_configuration, Outcome, ToolError};
// Import the tree types - Purpose: The shared shape
use crate::flattening::{Content, Node, DEEPEST_NESTING};
// Import the number rules - Purpose: Type plain values
use crate::number::{number_normalize, number_normalize_special};
// Import the value types - Purpose: Leaves
use crate::value::{Value, ValueKind};
// Import the event parser - Purpose: Read events one at a time, with their lines and without recursion
use yaml_rust2::{parser::Parser, scanner::TScalarStyle, Event};
// Import the map - Purpose: Remember anchored nodes
use std::collections::HashMap;

// Define the constant called MOST_NODES - Purpose: Bound the growth that aliases can cause
const MOST_NODES: usize = 200_000;

// Define the constant called BYTES_PER_NODE - Purpose: Long texts count as several nodes so copies are bounded in bytes too
const BYTES_PER_NODE: usize = 64;

// Define the type called Anchors - Purpose: Each anchored node with its size, by identifier
type Anchors = HashMap<usize, (Node, usize)>;

// Define the structure called Frame - Purpose: One container that is still open
struct Frame {
    // Field holding the node being built - Purpose: A map or a list
    node: Node,
    // Field holding the anchor identifier - Purpose: Zero means none
    anchor: usize,
    // Field holding a waiting map key - Purpose: The next node is its value
    key: Option<String>,
    // Field holding the node count before this container - Purpose: Measure its size
    before: usize,
}

// Define a function called yaml_reader_fail with a line - Purpose: Name the line and never quote content
fn yaml_reader_fail(line: usize, reason: &str) -> ToolError {
    // Return the error - Purpose: Exit code two
    error_model_configuration(&format!("the YAML {reason} at line {line}"))
}

// Define a function called yaml_reader_scalar with a text, a style and a line - Purpose: Type one value by the YAML core rules
fn yaml_reader_scalar(text: &str, style: TScalarStyle, line: usize) -> Node {
    // Choose the value - Purpose: Quoted and block values are always text
    let value = if style != TScalarStyle::Plain {
        // Keep it as text - Purpose: The author quoted it
        Value::new(ValueKind::Text, text, text)
    // Recognize the empty value - Purpose: Several spellings
    } else if matches!(text, "" | "~" | "null" | "Null" | "NULL") {
        // Return null - Purpose: One canonical form
        Value::new(ValueKind::Null, text, "null")
    // Recognize truth values - Purpose: Several spellings
    } else if matches!(text, "true" | "True" | "TRUE" | "false" | "False" | "FALSE") {
        // Return the boolean - Purpose: Lower case is canonical
        Value::new(ValueKind::Boolean, text, &text.to_ascii_lowercase())
    // Recognize numbers without grouping marks - Purpose: The core rules allow no underscores or binary form
    } else if let Some(number) = number_normalize(text).filter(|_| !text.contains('_') && !text.contains("0b")) {
        // Return the number - Purpose: Exact canonical form
        Value::new(ValueKind::Number, text, &number)
    // Recognize the dotted special numbers - Purpose: .inf and .nan
    } else if let Some(number) = number_normalize_special(text).filter(|_| text.trim_start_matches(['+', '-']).starts_with('.')) {
        // Return the number - Purpose: Canonical word
        Value::new(ValueKind::Number, text, &number)
    // Everything else is text - Purpose: Words such as adam
    } else {
        // Return the text - Purpose: Unchanged
        Value::new(ValueKind::Text, text, text)
    };
    // Return the leaf - Purpose: With its line
    Node { line, content: Content::Scalar(value) }
}

// Define a function called yaml_reader_read with a text - Purpose: Read one YAML document into the shared tree
pub fn yaml_reader_read(text: &str) -> Outcome<Node> {
    // Create the parser - Purpose: Events in order
    let mut parser = Parser::new_from_str(text);
    // Create the open containers, the anchors and the counters - Purpose: Build without recursion
    let (mut stack, mut anchors, mut nodes, mut documents): (Vec<Frame>, Anchors, usize, usize) = (Vec::new(), HashMap::new(), 0, 0);
    // Create the result - Purpose: An empty file has no settings
    let mut top = Node { line: 1, content: Content::Map(Vec::new()) };
    // Loop block: handle each event - Purpose: Until the stream ends
    loop {
        // Read the next event - Purpose: A scan error names only its line
        let (event, mark) = parser.next_token().map_err(|error| yaml_reader_fail(error.marker().line(), "is malformed"))?;
        // Remember the line - Purpose: For the node and for errors
        let line = mark.line();
        // Build a finished node or continue - Purpose: Containers finish at their end event
        let (mut finished, anchor, size) = match event {
            // The stream is over - Purpose: Leave the loop
            Event::StreamEnd => break,
            // A new document - Purpose: Only one is allowed because a later one would be ignored by most loaders
            Event::DocumentStart => {
                // Count it - Purpose: Detect the second
                documents += 1;
                // Refuse a second document - Purpose: No guessing
                if documents > 1 { return Err(yaml_reader_fail(line, "has a second document")); }
                // Read the next event - Purpose: Nothing to build
                continue;
            }
            // A container opens - Purpose: Push it
            Event::MappingStart(anchor, ref tag) | Event::SequenceStart(anchor, ref tag) => {
                // Refuse tags - Purpose: A tag can change the meaning in ways this reader does not follow
                if tag.is_some() { return Err(yaml_reader_fail(line, "uses a tag")); }
                // Refuse very deep documents - Purpose: Bound the tree
                if stack.len() >= DEEPEST_NESTING { return Err(yaml_reader_fail(line, "is nested too deeply")); }
                // Choose the shape - Purpose: Map or list
                let content = if matches!(event, Event::MappingStart(..)) { Content::Map(Vec::new()) } else { Content::List(Vec::new()) };
                // Count the container - Purpose: It is a node too
                nodes += 1;
                // Push it - Purpose: Members come next
                stack.push(Frame { node: Node { line, content }, anchor, key: None, before: nodes - 1 });
                // Read the next event - Purpose: Fill the container
                continue;
            }
            // A container closes - Purpose: It is finished
            Event::MappingEnd | Event::SequenceEnd => {
                // Take the open container - Purpose: The parser guarantees one
                let frame = stack.pop().ok_or_else(|| yaml_reader_fail(line, "is malformed"))?;
                // Measure its size - Purpose: Needed if an alias copies it
                let size = nodes - frame.before;
                // Return it - Purpose: Attach below
                (frame.node, frame.anchor, size)
            }
            // A value - Purpose: A leaf
            Event::Scalar(ref value, style, anchor, ref tag) => {
                // Refuse tags - Purpose: Same reason as for containers
                if tag.is_some() { return Err(yaml_reader_fail(line, "uses a tag")); }
                // Conditional block: the value is a map key - Purpose: Keys keep their written text
                if let Some(frame) = stack.last_mut().filter(|frame| frame.key.is_none() && matches!(frame.node.content, Content::Map(_))) {
                    // Refuse merge keys - Purpose: Their meaning differs between loaders
                    if value == "<<" && style == TScalarStyle::Plain { return Err(yaml_reader_fail(line, "uses a merge key")); }
                    // Refuse anchored keys - Purpose: Keys are names only
                    if anchor != 0 { return Err(yaml_reader_fail(line, "anchors a key")); }
                    // Count the bytes of the name - Purpose: Copies copy names too
                    nodes += value.len() / BYTES_PER_NODE;
                    // Keep the key - Purpose: The next node is its value
                    frame.key = Some(value.clone());
                    // Read the next event - Purpose: Read the value
                    continue;
                }
                // Weigh the leaf by its length - Purpose: Size accounting
                let weight = 1 + value.len() / BYTES_PER_NODE;
                // Count the leaf - Purpose: Size accounting
                nodes += weight;
                // Return the leaf - Purpose: Attach below
                (yaml_reader_scalar(value, style, line), anchor, weight)
            }
            // An alias - Purpose: Copy the anchored node within the limit
            Event::Alias(identifier) => {
                // Find the anchored node - Purpose: A self reference has none yet
                let (node, size) = anchors.get(&identifier).ok_or_else(|| yaml_reader_fail(line, "has an alias with no finished anchor"))?;
                // Refuse growth past the limit before copying - Purpose: A tiny file must not explode
                if nodes + size > MOST_NODES { return Err(yaml_reader_fail(line, "expands aliases past the limit")); }
                // Count the copy - Purpose: Size accounting
                nodes += size;
                // Return the copy - Purpose: Attach below
                (Node::clone(node), 0, *size)
            }
            // Stream start and document end - Purpose: Nothing to build
            _ => continue,
        };
        // Conditional block: the node is anchored - Purpose: A later alias may copy it
        if anchor != 0 { anchors.insert(anchor, (finished.clone(), size)); }
        // Attach the node - Purpose: To the open container or to the top
        match stack.last_mut() {
            // Inside a container - Purpose: Add as member or item
            Some(frame) => match &mut frame.node.content {
                // A map member - Purpose: A missing key means a key that is not a plain name
                Content::Map(members) => members.push((frame.key.take().ok_or_else(|| yaml_reader_fail(finished.line, "uses a key that is not a name"))?, finished)),
                // A list item - Purpose: Keep order
                Content::List(items) => items.push(finished),
                // A leaf never holds members - Purpose: Cannot happen
                Content::Scalar(_) => return Err(yaml_reader_fail(line, "is malformed")),
            },
            // The top of the document - Purpose: Keep it as the result
            None => {
                // Keep the line of the value - Purpose: Unchanged
                finished.line = finished.line.max(1);
                // Store the result - Purpose: One document
                top = finished;
            }
        }
    }
    // Return the tree - Purpose: Done
    Ok(top)
}
