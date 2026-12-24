// Import the error helper - Purpose: Bad TOML is a configuration error
use crate::error_model::{error_model_configuration, Outcome};
// Import the tree types - Purpose: The shared shape
use crate::flattening::{Content, Node, DEEPEST_NESTING};
// Import the number rules - Purpose: Numbers are normalized from their written text
use crate::number::{number_normalize, number_normalize_special};
// Import the value types - Purpose: Leaves
use crate::value::{Value, ValueKind};
// Import the TOML parser with positions - Purpose: Keep line numbers
use toml_edit::{Document, Item, TableLike};

// Define the structure called Lines - Purpose: Turn byte positions into line numbers
struct Lines<'a> {
    // Field holding the text - Purpose: Written forms are sliced from it
    text: &'a str,
    // Field holding the positions of line breaks - Purpose: Found once
    breaks: Vec<usize>,
}

// Define the methods of Lines - Purpose: Positions and written forms
impl Lines<'_> {
    // Define a function called line with a position - Purpose: Count the breaks before it
    fn line(&self, position: usize) -> usize { self.breaks.partition_point(|found| *found < position) + 1 }

    // Define a function called table with a table and a depth - Purpose: Convert one table
    fn table(&self, table: &dyn TableLike, line: usize, depth: usize) -> Outcome<Node> {
        // Refuse very deep documents - Purpose: Protect the stack
        if depth > DEEPEST_NESTING { return Err(error_model_configuration("the TOML is nested too deeply")); }
        // Create the member list - Purpose: Pairs of name and value
        let mut members = Vec::new();
        // Loop block: for each pair - Purpose: Convert its value
        for (name, item) in table.iter() { members.push((name.to_string(), self.item(item, table.key(name).and_then(|key| key.span()).map_or(line, |span| self.line(span.start)), depth + 1)?)); }
        // Return the map - Purpose: Done
        Ok(Node { line, content: Content::Map(members) })
    }

    // Define a function called item with an item, a line and a depth - Purpose: Convert any TOML item
    fn item(&self, item: &Item, line: usize, depth: usize) -> Outcome<Node> {
        // Refuse very deep documents - Purpose: Protect the stack
        if depth > DEEPEST_NESTING { return Err(error_model_configuration("the TOML is nested too deeply")); }
        // Conditional block: a table of either form - Purpose: Walk it
        if let Some(table) = item.as_table_like() { return self.table(table, line, depth); }
        // Conditional block: an array of tables - Purpose: A list of maps
        if let Some(tables) = item.as_array_of_tables() {
            // Convert each table - Purpose: Keep order
            let items = tables.iter().map(|table| self.table(table, table.span().map_or(line, |span| self.line(span.start)), depth + 1)).collect::<Outcome<Vec<_>>>()?;
            // Return the list - Purpose: Done
            return Ok(Node { line, content: Content::List(items) });
        }
        // Require a value - Purpose: Every other item is one
        let value = item.as_value().ok_or_else(|| error_model_configuration("the TOML holds an empty item"))?;
        // Return the value node - Purpose: Convert it
        self.value(value, line, depth)
    }

    // Define a function called value with a value, a line and a depth - Purpose: Convert one TOML value
    fn value(&self, value: &toml_edit::Value, line: usize, depth: usize) -> Outcome<Node> {
        // Refuse very deep documents - Purpose: Protect the stack
        if depth > DEEPEST_NESTING { return Err(error_model_configuration("the TOML is nested too deeply")); }
        // Find the line of the value itself - Purpose: Array items may sit on other lines
        let line = value.span().map_or(line, |span| self.line(span.start));
        // Take the written form - Purpose: Numbers are normalized from the text, not from a binary fraction
        let written = value.span().and_then(|span| self.text.get(span)).unwrap_or("").trim();
        // Choose by type - Purpose: Containers recurse
        let content = match value {
            // An inline table - Purpose: A map
            toml_edit::Value::InlineTable(table) => return self.table(table, line, depth),
            // An array - Purpose: A list
            toml_edit::Value::Array(array) => Content::List(array.iter().map(|item| self.value(item, line, depth + 1)).collect::<Outcome<Vec<_>>>()?),
            // Text - Purpose: A text leaf
            toml_edit::Value::String(text) => Content::Scalar(Value::new(ValueKind::Text, text.value(), text.value())),
            // A truth value - Purpose: A boolean leaf
            toml_edit::Value::Boolean(flag) => Content::Scalar(Value::new(ValueKind::Boolean, written, &flag.value().to_string())),
            // A date or time - Purpose: Compared as written text
            toml_edit::Value::Datetime(moment) => Content::Scalar(Value::new(ValueKind::Text, written, &moment.value().to_string())),
            // A whole or decimal number - Purpose: Normalize the written text
            toml_edit::Value::Integer(_) | toml_edit::Value::Float(_) => Content::Scalar(Value::new(ValueKind::Number, written, &number_normalize(written).or_else(|| number_normalize_special(written)).ok_or_else(|| error_model_configuration(&format!("the TOML number at line {line} cannot be read")))?)),
        };
        // Return the node - Purpose: With its line
        Ok(Node { line, content })
    }
}

// Define a function called toml_reader_read with a text - Purpose: Read one TOML document into the shared tree
pub fn toml_reader_read(text: &str) -> Outcome<Node> {
    // Find the line breaks - Purpose: Needed for line numbers
    let lines = Lines { text, breaks: text.match_indices('\n').map(|(position, _)| position).collect() };
    // Parse - Purpose: The error names only its line, because the full text of the error quotes the file
    let document = Document::parse(text).map_err(|error| error_model_configuration(&format!("the TOML is malformed at line {}", error.span().map_or(1, |span| lines.line(span.start)))))?;
    // Convert the top table - Purpose: Done
    lines.table(document.as_table(), 1, 0)
}
