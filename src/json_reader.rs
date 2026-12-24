// Import the error helper - Purpose: Bad JSON is a configuration error
use crate::error_model::{error_model_configuration, Outcome, ToolError};
// Import the tree types - Purpose: The shared shape
use crate::flattening::{Content, Node, DEEPEST_NESTING};
// Import the number rules - Purpose: Numbers keep their written text
use crate::number::number_normalize;
// Import the value types - Purpose: Leaves
use crate::value::{Value, ValueKind};

// Define the structure called Cursor - Purpose: Remember the reading position
struct Cursor<'a> {
    // Field holding the text - Purpose: The whole document
    text: &'a str,
    // Field holding the byte position - Purpose: Where reading continues
    position: usize,
    // Field holding the line number - Purpose: Findings name lines
    line: usize,
}

// Define the methods of the cursor - Purpose: A small strict JSON reader
impl Cursor<'_> {
    // Define a function called fail - Purpose: Name the line and never quote the content, which may hold secrets
    fn fail(&self) -> ToolError { error_model_configuration(&format!("the JSON is malformed at line {}", self.line)) }

    // Define a function called peek - Purpose: Look at the next byte after white space
    fn peek(&mut self) -> Option<u8> {
        // Loop block: skip white space - Purpose: Count lines on the way
        while let Some(byte @ (b' ' | b'\t' | b'\r' | b'\n')) = self.text.as_bytes().get(self.position) {
            // Count a new line - Purpose: Keep the line number right
            if *byte == b'\n' { self.line += 1; }
            // Step forward - Purpose: Consume the white space
            self.position += 1;
        }
        // Return the next byte - Purpose: None at the end
        self.text.as_bytes().get(self.position).copied()
    }

    // Define a function called expect with a byte - Purpose: Consume one required mark
    fn expect(&mut self, wanted: u8) -> Outcome<()> {
        // Refuse anything else - Purpose: Strict reading
        if self.peek() != Some(wanted) { return Err(self.fail()); }
        // Step forward - Purpose: Consume the mark
        self.position += 1;
        // Report success - Purpose: The mark was there
        Ok(())
    }

    // Define a function called string - Purpose: Read one quoted text with its escapes
    fn string(&mut self) -> Outcome<String> {
        // Require the opening quote - Purpose: Texts are quoted
        self.expect(b'"')?;
        // Remember the start - Purpose: The quotes belong to the slice
        let start = self.position - 1;
        // Loop block: find the closing quote - Purpose: Skip escaped characters
        loop {
            // Read one byte - Purpose: The end of input is an error
            match self.text.as_bytes().get(self.position) {
                // The closing quote - Purpose: The text is complete
                Some(b'"') => break,
                // An escape - Purpose: Skip the escaped byte too
                Some(b'\\') => self.position += 2,
                // Any other byte - Purpose: Control characters are not allowed raw
                Some(byte) if *byte >= 0x20 => self.position += 1,
                // Anything else - Purpose: Unfinished or invalid text
                _ => return Err(self.fail()),
            }
        }
        // Step over the closing quote - Purpose: Consume it
        self.position += 1;
        // Decode with the standard library of JSON - Purpose: Escapes are handled by proven code
        self.text.get(start..self.position).and_then(|slice| serde_json::from_str(slice).ok()).ok_or_else(|| self.fail())
    }

    // Define a function called node with a depth - Purpose: Read one value of any shape
    fn node(&mut self, depth: usize) -> Outcome<Node> {
        // Refuse very deep documents - Purpose: Protect the stack
        if depth > DEEPEST_NESTING { return Err(error_model_configuration("the JSON is nested too deeply")); }
        // Look ahead - Purpose: The first byte decides the shape
        let first = self.peek().ok_or_else(|| self.fail())?;
        // Remember the line - Purpose: The value starts here
        let line = self.line;
        // Choose by the first byte - Purpose: Map, list, text or word
        let content = match first {
            // A map - Purpose: Pairs of name and value
            b'{' => {
                // Consume the brace - Purpose: Enter the map
                self.position += 1;
                // Create the member list - Purpose: Repeats stay visible
                let mut members = Vec::new();
                // Loop block: read members until the closing brace - Purpose: Commas separate them
                while self.peek() != Some(b'}') {
                    // Require a comma between members - Purpose: Strict reading
                    if !members.is_empty() { self.expect(b',')?; }
                    // Look for the next name - Purpose: Update the line before reading it
                    self.peek();
                    // Read the name - Purpose: Names are quoted
                    let name = self.string()?;
                    // Require the colon - Purpose: It separates name and value
                    self.expect(b':')?;
                    // Read the value - Purpose: Recurse
                    members.push((name, self.node(depth + 1)?));
                }
                // Consume the closing brace - Purpose: Leave the map
                self.position += 1;
                // Return the map - Purpose: Done
                Content::Map(members)
            }
            // A list - Purpose: Values in order
            b'[' => {
                // Consume the bracket - Purpose: Enter the list
                self.position += 1;
                // Create the item list - Purpose: Keep order
                let mut items = Vec::new();
                // Loop block: read items until the closing bracket - Purpose: Commas separate them
                while self.peek() != Some(b']') {
                    // Require a comma between items - Purpose: Strict reading
                    if !items.is_empty() { self.expect(b',')?; }
                    // Read the item - Purpose: Recurse
                    items.push(self.node(depth + 1)?);
                }
                // Consume the closing bracket - Purpose: Leave the list
                self.position += 1;
                // Return the list - Purpose: Done
                Content::List(items)
            }
            // A quoted text - Purpose: A leaf
            b'"' => {
                // Read the text - Purpose: Decode escapes
                let text = self.string()?;
                // Return the leaf - Purpose: Done
                Content::Scalar(Value::new(ValueKind::Text, &text, &text))
            }
            // A word or a number - Purpose: true, false, null or digits
            _ => {
                // Remember the start - Purpose: Slice the word
                let start = self.position;
                // Loop block: consume word characters - Purpose: Stop at marks and white space
                while self.text.as_bytes().get(self.position).is_some_and(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(byte)) { self.position += 1; }
                // Take the word - Purpose: Classify it
                let word = &self.text[start..self.position];
                // Choose by word - Purpose: Only the JSON forms are allowed
                match word {
                    // The two truth values - Purpose: A boolean leaf
                    "true" | "false" => Content::Scalar(Value::new(ValueKind::Boolean, word, word)),
                    // The empty value - Purpose: A null leaf
                    "null" => Content::Scalar(Value::new(ValueKind::Null, word, "null")),
                    // A number - Purpose: Checked by the JSON number rules and normalized from the text
                    _ if serde_json::from_str::<serde::de::IgnoredAny>(word).is_ok() => Content::Scalar(Value::new(ValueKind::Number, word, &number_normalize(word).ok_or_else(|| self.fail())?)),
                    // Anything else - Purpose: Not JSON
                    _ => return Err(self.fail()),
                }
            }
        };
        // Return the node - Purpose: With its starting line
        Ok(Node { line, content })
    }
}

// Define a function called json_reader_read with a text - Purpose: Read one whole JSON document
pub fn json_reader_read(text: &str) -> Outcome<Node> {
    // Start at the beginning - Purpose: Line numbers start at one
    let mut cursor = Cursor { text, position: 0, line: 1 };
    // Read the value - Purpose: The document
    let node = cursor.node(0)?;
    // Refuse trailing content - Purpose: One document only
    if cursor.peek().is_some() { return Err(cursor.fail()); }
    // Return the tree - Purpose: Done
    Ok(node)
}
