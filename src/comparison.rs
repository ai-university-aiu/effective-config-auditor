// Import the error helper - Purpose: Nothing to compare is a configuration error
use crate::error_model::{error_model_configuration, Outcome};
// Import the flat document types - Purpose: The inputs
use crate::flattening::{Entry, FlatDocument};
// Import the log reader - Purpose: Observed values
use crate::log_reader::{log_reader_observe, Observation, Observed};
// Import the masking rule - Purpose: Secrets are never shown
use crate::mask::{mask_applies, MASKED};
// Import the output shapes - Purpose: The result
use crate::report::{Finding, Report, Shown, Sources};
// Import the user rules - Purpose: Policy, key map and matching
use crate::settings::{settings_glob_matches, KeyMap, LogOccurrence, Policy, Strictness};
// Import the equality rules - Purpose: Files with files and files with logs
use crate::value::{value_equal, value_matches_log, ValueKind};
// Import the ordered containers - Purpose: Stable order
use std::collections::{BTreeMap, BTreeSet};

// Define the constant called SHOWN_LENGTH - Purpose: A report never copies more than this much of one log value
const SHOWN_LENGTH: usize = 500;

// Define the structure called Inputs - Purpose: Everything that was read
pub struct Inputs {
    // Field holding the declared files with their names - Purpose: Later files override earlier ones
    pub declared: Vec<(String, FlatDocument)>,
    // Field holding the resolved dump - Purpose: Optional
    pub resolved: Option<(String, FlatDocument)>,
    // Field holding the log name and text - Purpose: Optional
    pub log: Option<(String, String)>,
    // Field holding the key map - Purpose: Needed to read values from the log
    pub key_map: Option<KeyMap>,
    // Field holding the policy - Purpose: The user's choices
    pub policy: Policy,
    // Field holding the keys the job says it read - Purpose: Optional
    pub read_keys: Option<Vec<String>>,
}

// Define the type called Merged - Purpose: Each declared key with the file that gave it
pub type Merged<'a> = BTreeMap<String, (&'a str, &'a Entry)>;

// Define a function called comparison_is_within with a key and a parent - Purpose: Tell whether a key lies beneath another
pub fn comparison_is_within(key: &str, parent: &str) -> bool {
    // Require the parent followed by a dot or a bracket - Purpose: lr_decay is not beneath lr
    key.strip_prefix(parent).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
}

// Define a function called comparison_merge with the declared files - Purpose: Apply the override order
pub fn comparison_merge(declared: &[(String, FlatDocument)]) -> Merged<'_> {
    // Create the result - Purpose: Filled file by file
    let mut merged: Merged = BTreeMap::new();
    // Loop block: for each file in order - Purpose: Later files win
    for (name, document) in declared {
        // Remove what this file replaces from the earlier files - Purpose: Only when there are earlier files
        if !merged.is_empty() { comparison_remove_replaced(&mut merged, document); }
        // Store the new entries - Purpose: With their file, except an empty map where earlier members remain
        for (key, entry) in document { if !(entry.value.kind == ValueKind::EmptyMap && merged.range(format!("{key}.")..).next().is_some_and(|(other, _)| comparison_is_within(other, key))) { merged.insert(key.clone(), (name.as_str(), entry)); } }
    }
    // Return the merged settings - Purpose: Done
    merged
}

// Define a function called comparison_remove_replaced with the earlier settings and a later file - Purpose: A later value replaces a whole map, list or scalar at its path, in time close to linear
fn comparison_remove_replaced(merged: &mut Merged, document: &FlatDocument) {
    // Collect the beginnings whose earlier entries are replaced - Purpose: Each is removed once
    let mut beginnings: BTreeSet<String> = BTreeSet::new();
    // Loop block: for each new key - Purpose: Find parents and children it replaces
    for key in document.keys() {
        // Loop block: for each level above the key - Purpose: A map or list replaces an earlier scalar there
        for (position, _) in key.match_indices(['.', '[']) { merged.remove(&key[..position]); }
        // Remember the children of the key - Purpose: A scalar replaces an earlier map or list
        if document[key].value.kind != ValueKind::EmptyMap { beginnings.extend([format!("{key}."), format!("{key}[")]); }
        // Remember the outermost list of the key - Purpose: A later list replaces the whole earlier list
        if let Some(position) = key.find('[') { beginnings.insert(key[..=position].to_string()); }
    }
    // Loop block: remove every earlier entry under each beginning - Purpose: Keys with a common beginning are neighbours in order
    for beginning in beginnings {
        // Collect the neighbours - Purpose: The map cannot change while it is read
        let found: Vec<String> = merged.range(beginning.clone()..).take_while(|(key, _)| key.starts_with(&beginning)).map(|(key, _)| key.clone()).collect();
        // Remove them - Purpose: They are replaced
        for key in found { merged.remove(&key); }
    }
}

// Define the structure called Collector - Purpose: Gather findings and notes with masking applied
struct Collector<'a> {
    // Field holding the policy - Purpose: Decides masking
    policy: &'a Policy,
    // Field holding the findings - Purpose: Failures
    findings: Vec<Finding>,
    // Field holding the notes - Purpose: Information
    notes: Vec<Finding>,
}

// Define the structure called Context - Purpose: The values of one key
pub struct Context {
    // Field holding the key - Purpose: Which setting
    pub key: String,
    // Field holding the declared value - Purpose: As shown
    pub declared: Option<Shown>,
    // Field holding the resolved value - Purpose: As shown
    pub resolved: Option<Shown>,
    // Field holding the observed values - Purpose: As shown
    pub observed: Vec<Shown>,
}

// Define the methods of Collector - Purpose: One place to add items
impl Collector<'_> {
    // Define a function called add with a context, a kind, a strictness and a message - Purpose: Build one item
    fn add(&mut self, context: &Context, kind: &str, strictness: Strictness, message: &str) {
        // Copy the values - Purpose: Each item is complete on its own
        let finding = Finding { key: context.key.clone(), kind: kind.to_string(), message: message.to_string(), declared: context.declared.clone(), resolved: context.resolved.clone(), observed: context.observed.clone() };
        // File it - Purpose: Finding or note
        match strictness { Strictness::Finding => self.findings.push(finding), Strictness::Note => self.notes.push(finding) }
    }
}

// Define a function called comparison_shown with a key, a file, an entry and a policy - Purpose: Prepare one file value for output
pub fn comparison_shown(key: &str, location: &str, entry: &Entry, policy: &Policy) -> Shown {
    // Hide secrets - Purpose: Comparing already happened on the real value
    let value = if mask_applies(key, policy) { MASKED.to_string() } else { entry.value.text.clone() };
    // Return the shown value - Purpose: With type, file and line
    Shown { value, value_type: entry.value.type_name().to_string(), location: location.to_string(), line: entry.line }
}

// Define a function called comparison_shown_log with a key, a file, observations and a policy - Purpose: Prepare log values for output
pub fn comparison_shown_log(key: &str, location: &str, observations: &[Observation], policy: &Policy) -> Vec<Shown> {
    // Convert each observation - Purpose: Hide secrets
    observations.iter().map(|seen| Shown { value: if mask_applies(key, policy) { MASKED.to_string() } else { seen.value.chars().take(SHOWN_LENGTH).collect() }, value_type: "log_text".to_string(), location: location.to_string(), line: seen.line }).collect()
}

// Define a function called comparison_select with observations and the occurrence rule - Purpose: Keep the matches the policy counts
pub fn comparison_select(observed: Option<&Observed>, rule: LogOccurrence) -> Vec<Observation> {
    // Choose by rule - Purpose: Nothing observed gives an empty list
    observed.map_or_else(Vec::new, |found| match rule { LogOccurrence::All => found.distinct.clone(), LogOccurrence::First => vec![found.first.clone()], LogOccurrence::Last => vec![found.last.clone()] })
}

// Define a function called comparison_compare with the inputs - Purpose: Apply every rule and build the report
pub fn comparison_compare(inputs: &Inputs) -> Outcome<Report> {
    // Name the policy - Purpose: Used everywhere
    let policy = &inputs.policy;
    // Merge the declared files - Purpose: One declared view
    let declared = comparison_merge(&inputs.declared);
    // Read the log when there are patterns - Purpose: Observed values and run identifiers
    let (observed, identifiers) = match (&inputs.log, &inputs.key_map) { (Some((_, text)), Some(key_map)) => log_reader_observe(text, key_map), _ => Default::default() };
    // Name the log - Purpose: Shown with observations
    let log_name = inputs.log.as_ref().map_or("", |(name, _)| name.as_str());
    // Collect every key - Purpose: From files and from the key map
    let mut keys: BTreeSet<&str> = declared.keys().map(String::as_str).collect();
    // Add the resolved keys - Purpose: Defaults and additions
    keys.extend(inputs.resolved.iter().flat_map(|(_, document)| document.keys().map(String::as_str)));
    // Add the mapped keys - Purpose: A key can be asked for that no file holds
    if inputs.log.is_some() { keys.extend(inputs.key_map.iter().flat_map(|key_map| key_map.keys.keys().map(String::as_str))); }
    // Create the collector and the counters - Purpose: Filled by the loop
    let (mut collector, mut compared, mut checked) = (Collector { policy, findings: Vec::new(), notes: Vec::new() }, 0, 0);
    // Index the read list - Purpose: Each key is looked up without scanning the list
    let read: BTreeSet<&str> = inputs.read_keys.iter().flatten().map(String::as_str).collect();
    // Loop block: for each key in order - Purpose: Apply the rules
    for key in keys {
        // Skip ignored keys - Purpose: The user's choice
        if policy.ignore_keys.iter().any(|pattern| settings_glob_matches(pattern, key)) { continue; }
        // Look the key up in the declared view - Purpose: May be absent
        let from_declared = declared.get(key);
        // Look the key up in the resolved dump - Purpose: May be absent
        let from_resolved = inputs.resolved.as_ref().and_then(|(name, document)| document.get(key).map(|entry| (name.as_str(), entry)));
        // Find the pattern of this key - Purpose: Only mapped keys are checked in the log
        let mapped = inputs.log.is_some() && inputs.key_map.as_ref().is_some_and(|key_map| key_map.keys.contains_key(key));
        // Choose the observations - Purpose: By the occurrence rule
        let seen = comparison_select(observed.get(key), policy.log_occurrence);
        // Build the context - Purpose: Shown with every item of this key
        let context = Context { key: key.to_string(), declared: from_declared.map(|(name, entry)| comparison_shown(key, name, entry, collector.policy)), resolved: from_resolved.map(|(name, entry)| comparison_shown(key, name, entry, collector.policy)), observed: comparison_shown_log(key, log_name, &seen, collector.policy) };
        // Count keys that two sources speak about - Purpose: The reach of the verdict
        if (from_declared.is_some() && inputs.resolved.is_some()) || (from_resolved.is_some() && !inputs.declared.is_empty()) || (mapped && !seen.is_empty()) { compared += 1; }
        // Compare the two files - Purpose: Only when both kinds were given
        if inputs.resolved.is_some() && !inputs.declared.is_empty() {
            // Choose by presence - Purpose: Four cases
            match (from_declared, from_resolved) {
                // Declared but lost - Purpose: The job did not get the setting
                (Some(_), None) => collector.add(&context, "missing_from_resolved", Strictness::Finding, "the key is declared but the resolved dump does not have it"),
                // Both present and different - Purpose: An override or a mistake
                (Some((_, left)), Some((_, right))) if !value_equal(&left.value, &right.value) => {
                    // Check the expected overrides - Purpose: Expected differences are notes
                    let allowed = policy.allowed_overrides.iter().any(|pattern| settings_glob_matches(pattern, key));
                    // Add the matching item - Purpose: Say which case it is
                    if allowed { collector.add(&context, "allowed_override", Strictness::Note, "the values differ and the policy expects an override"); } else { collector.add(&context, "declared_differs_from_resolved", Strictness::Finding, "the declared value and the resolved value differ in value or type"); }
                }
                // A new item in a declared list - Purpose: The list changed, which is not a default
                (None, Some(_)) if comparison_extends_list(key, &declared) => collector.add(&context, "added_list_item", Strictness::Finding, "the resolved list has an item that the declared list does not have"),
                // A key only the dump has - Purpose: Usually a default
                (None, Some(_)) => collector.add(&context, "added_by_resolved", policy.resolved_only, "the resolved dump has a key that no declared file has"),
                // Equal or absent from both - Purpose: Nothing to say
                _ => {}
            }
        }
        // Compare with the log - Purpose: Only for mapped keys
        if mapped {
            // Choose the reference - Purpose: The resolved value is what the job says it used
            let reference = from_resolved.map(|(_, entry)| entry).or(from_declared.map(|(_, entry)| *entry));
            // Conditional block: nothing was seen - Purpose: Never counted as agreement
            if seen.is_empty() {
                // Add the unobserved item - Purpose: By the policy
                collector.add(&context, "unobserved", policy.unobserved, "no log line matched the pattern, so the value was not checked");
                // Move to the next key - Purpose: There is nothing to compare
                continue;
            }
            // Count the checked key - Purpose: The log spoke about it
            checked += 1;
            // Report changing values - Purpose: Only the all rule can see more than one
            if seen.len() > 1 { collector.add(&context, "conflicting_observations", Strictness::Finding, "the log shows more than one value for this key"); }
            // Choose by reference - Purpose: A value with no record is its own problem
            match reference {
                // No file holds the key - Purpose: The record is missing
                None => collector.add(&context, "observed_without_record", Strictness::Finding, "the log shows a value for a key that no file holds"),
                // Some observation differs - Purpose: The log and the record disagree
                Some(entry) if seen.iter().any(|item| !value_matches_log(&entry.value, &item.value)) => collector.add(&context, "observed_differs", Strictness::Finding, if from_resolved.is_some() { "the log shows a value that differs from the resolved value" } else { "the log shows a value that differs from the declared value" }),
                // All agree - Purpose: Nothing to say
                Some(_) => {}
            }
        }
        // Check the read list - Purpose: A declared key that was never read did nothing
        if inputs.read_keys.is_some() && from_declared.is_some() {
            // Add the finding when neither the key nor a parent was read - Purpose: Reading a whole section reads its members
            if !read.contains(key) && !key.match_indices(['.', '[']).any(|(position, _)| read.contains(&key[..position])) { collector.add(&context, "declared_never_read", Strictness::Finding, "the key is declared but the job's read list does not have it"); }
        }
    }
    // Check the run identifier - Purpose: A log from another run proves nothing
    if let (Some((_, _)), Some((key, _))) = (&inputs.log, inputs.key_map.as_ref().and_then(|key_map| key_map.run_identifier.as_ref())) {
        // Find the expected identifier - Purpose: Prefer the resolved dump
        let from_resolved = inputs.resolved.as_ref().and_then(|(name, document)| document.get(key).map(|entry| (name.as_str(), entry)));
        // Fall back to the declared view - Purpose: Without a dump
        let from_declared = declared.get(key.as_str());
        // Take the observations - Purpose: Every different identifier counts, whatever the occurrence rule
        let seen = comparison_select(identifiers.get(key), LogOccurrence::All);
        // Build the context - Purpose: Shown with the item
        let context = Context { key: key.clone(), declared: from_declared.map(|(name, entry)| comparison_shown(key, name, entry, policy)), resolved: from_resolved.map(|(name, entry)| comparison_shown(key, name, entry, policy)), observed: comparison_shown_log(key, log_name, &seen, policy) };
        // Choose by what is known - Purpose: Compare only when both sides exist
        match from_resolved.map(|(_, entry)| entry).or(from_declared.map(|(_, entry)| *entry)) {
            // Another run wrote some of the log - Purpose: A finding
            Some(entry) if seen.iter().any(|item| !value_matches_log(&entry.value, &item.value)) => collector.add(&context, "stale_log", Strictness::Finding, "the log names a different run identifier"),
            // The identifier matches - Purpose: Nothing to say
            Some(_) if !seen.is_empty() => {}
            // One side is missing - Purpose: Say that the check did not happen
            _ => collector.add(&context, "run_identifier_unverified", Strictness::Note, "the run identifier was not found on both sides, so it was not checked"),
        }
    }
    // Take the lists - Purpose: Sort them next
    let Collector { mut findings, mut notes, .. } = collector;
    // Refuse a comparison that compared nothing - Purpose: It would look like success
    if compared == 0 && findings.is_empty() { return Err(error_model_configuration("nothing was compared: the sources share no key and the key map names no key to check")); }
    // Sort both lists - Purpose: Stable output
    for list in [&mut findings, &mut notes] { list.sort_by(|left, right| (&left.key, &left.kind).cmp(&(&right.key, &right.kind))); }
    // Return the report - Purpose: The verdict follows the findings
    Ok(Report { schema_version: "1".to_string(), tool: env!("CARGO_PKG_NAME").to_string(), tool_version: env!("CARGO_PKG_VERSION").to_string(), verdict: comparison_verdict(&findings), sources: comparison_sources(inputs), keys_compared: compared, keys_checked_in_log: checked, findings, notes })
}

// Define a function called comparison_extends_list with a key and the declared view - Purpose: Tell whether a key is a new item of a declared list
fn comparison_extends_list(key: &str, declared: &Merged) -> bool {
    // Look at every list level of the key - Purpose: A declared item or an empty declared list at that level counts
    key.match_indices('[').any(|(position, _)| declared.contains_key(&key[..position]) || declared.range(key[..=position].to_string()..).next().is_some_and(|(other, _)| other.starts_with(&key[..=position])))
}

// Define a function called comparison_verdict with findings - Purpose: The gate
pub fn comparison_verdict(findings: &[Finding]) -> String {
    // Agree only with no findings - Purpose: Any finding fails
    if findings.is_empty() { "agree".to_string() } else { "disagree".to_string() }
}

// Define a function called comparison_sources with the inputs - Purpose: Name the files
pub fn comparison_sources(inputs: &Inputs) -> Sources {
    // Collect the names - Purpose: As the user gave them
    Sources { declared: inputs.declared.iter().map(|(name, _)| name.clone()).collect(), resolved: inputs.resolved.as_ref().map(|(name, _)| name.clone()), log: inputs.log.as_ref().map(|(name, _)| name.clone()) }
}
