// Import the key map - Purpose: The patterns
use crate::settings::KeyMap;
// Import the log equality rule - Purpose: Keep distinct values only
use crate::value::value_log_canonical;
// Import the ordered map - Purpose: Stable order
use std::collections::BTreeMap;

// Define the constant called MOST_DISTINCT - Purpose: Bound what one key can collect
const MOST_DISTINCT: usize = 20;

// Define the constant called LONGEST_VALUE - Purpose: A loose pattern cannot keep whole huge lines; no real setting is this long
const LONGEST_VALUE: usize = 4096;

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the structure called Observation - Purpose: One value seen in the log
pub struct Observation {
    // Field holding the captured text - Purpose: Compared and shown
    pub value: String,
    // Field holding the line number - Purpose: The reader can find it
    pub line: usize,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone)]
// Define the structure called Observed - Purpose: Everything seen for one key
pub struct Observed {
    // Field holding the first match - Purpose: For the first occurrence rule
    pub first: Observation,
    // Field holding the last match - Purpose: For the last occurrence rule
    pub last: Observation,
    // Field holding the first line of each different value - Purpose: Detect changes without keeping every line
    pub distinct: Vec<Observation>,
}

// Define a function called log_reader_record with a table, a key and an observation - Purpose: Add one match
fn log_reader_record(table: &mut BTreeMap<String, Observed>, key: &str, observation: Observation) {
    // Find or create the slot - Purpose: The first match fills all three fields
    let slot = table.entry(key.to_string()).or_insert_with(|| Observed { first: observation.clone(), last: observation.clone(), distinct: Vec::new() });
    // Add a new different value - Purpose: Within the limit
    if slot.distinct.len() < MOST_DISTINCT && !slot.distinct.iter().any(|seen| value_log_canonical(&seen.value) == value_log_canonical(&observation.value)) { slot.distinct.push(observation.clone()); }
    // Keep the newest match - Purpose: For the last occurrence rule
    slot.last = observation;
}

// Define a function called log_reader_observe with the log text and the key map - Purpose: Pull observed values from the log
pub fn log_reader_observe(text: &str, key_map: &KeyMap) -> (BTreeMap<String, Observed>, BTreeMap<String, Observed>) {
    // Create the two tables - Purpose: Settings and the run identifier are kept apart
    let (mut settings, mut identifiers) = (BTreeMap::new(), BTreeMap::new());
    // Collect the patterns with their target - Purpose: One loop serves both
    let patterns: Vec<(&String, &regex::Regex, bool)> = key_map.keys.iter().map(|(key, pattern)| (key, pattern, false)).chain(key_map.run_identifier.iter().map(|(key, pattern)| (key, pattern, true))).collect();
    // Loop block: for each line - Purpose: Line numbers start at one
    for (index, line) in text.split('\n').enumerate() {
        // Loop block: for each pattern - Purpose: A line may hold several settings
        for (key, pattern, is_identifier) in &patterns {
            // Loop block: for each match on the line - Purpose: Progress bars put many matches on one line
            for captures in pattern.captures_iter(line.trim_end_matches('\r')) {
                // Skip a match whose group took no part - Purpose: Nothing was captured
                let Some(found) = captures.get(1) else { continue };
                // Choose the table - Purpose: Identifier or setting
                let table = if *is_identifier { &mut identifiers } else { &mut settings };
                // Record the value, shortened if very long - Purpose: Bounded output
                log_reader_record(table, key, Observation { value: found.as_str().chars().take(LONGEST_VALUE).collect(), line: index + 1 });
            }
        }
    }
    // Return both tables - Purpose: Done
    (settings, identifiers)
}

// Define a function called log_reader_mentions with the log text and a key - Purpose: Point at lines that name a key without reading values from them
pub fn log_reader_mentions(text: &str, key: &str) -> Vec<usize> {
    // Take the last level of the key - Purpose: Logs often print only that
    let last = key.rsplit('.').next().unwrap_or(key);
    // Collect the numbers of the first matching lines - Purpose: Numbers only, so no secret is copied
    text.split('\n').enumerate().filter(|(_, line)| line.contains(key) || line.contains(last)).map(|(index, _)| index + 1).take(MOST_DISTINCT).collect()
}
