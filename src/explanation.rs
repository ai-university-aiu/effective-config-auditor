// Import the comparison pieces - Purpose: The same rules, filtered to one key
use crate::comparison::{comparison_compare, comparison_merge, comparison_select, comparison_shown, comparison_shown_log, comparison_sources, comparison_verdict, Inputs};
// Import the error helpers - Purpose: An unknown key is a configuration error
use crate::error_model::{error_model_configuration, ErrorKind, Outcome};
// Import the log reader - Purpose: Observations and mentions
use crate::log_reader::{log_reader_mentions, log_reader_observe};
// Import the output shapes - Purpose: The result
use crate::report::{Explanation, Finding};
// Import the policy types - Purpose: Occurrence rule
use crate::settings::{settings_glob_matches, LogOccurrence, Strictness};

// Define a function called explanation_explain with the inputs and a key - Purpose: Show everything known about one key
pub fn explanation_explain(inputs: &Inputs, key: &str) -> Outcome<Explanation> {
    // Name the policy - Purpose: Masking and occurrence rule
    let policy = &inputs.policy;
    // Collect every declared occurrence - Purpose: Show what later files replaced
    let declared_occurrences: Vec<_> = inputs.declared.iter().filter_map(|(name, document)| document.get(key).map(|entry| comparison_shown(key, name, entry, policy))).collect();
    // Find the resolved value - Purpose: May be absent
    let resolved = inputs.resolved.as_ref().and_then(|(name, document)| document.get(key).map(|entry| comparison_shown(key, name, entry, policy)));
    // Tell whether a pattern exists - Purpose: Without one, the log gives only mentions
    let mapped = inputs.key_map.as_ref().is_some_and(|key_map| key_map.keys.contains_key(key) || key_map.run_identifier.as_ref().is_some_and(|(name, _)| name == key));
    // Refuse a key nobody knows - Purpose: Usually a typing mistake
    if declared_occurrences.is_empty() && resolved.is_none() && !mapped { return Err(error_model_configuration(&format!("the key {key:?} is in no file and not in the key map"))); }
    // Read the observations of the key - Purpose: All of them, so the reader sees every value
    let observed = match (&inputs.log, &inputs.key_map) { (Some((name, text)), Some(key_map)) => { let (settings, identifiers) = log_reader_observe(text, key_map); comparison_shown_log(key, name, &comparison_select(settings.get(key).or_else(|| identifiers.get(key)), LogOccurrence::All), policy) } _ => Vec::new() };
    // Point at mentioning lines when there is no pattern - Purpose: Help the user write one
    let log_mentions = match &inputs.log { Some((_, text)) if !mapped => log_reader_mentions(text, key), _ => Vec::new() };
    // Run the full comparison - Purpose: One set of rules for both commands
    let (mut findings, mut notes) = match comparison_compare(inputs) {
        // Keep the items of this key - Purpose: Filter the report
        Ok(report) => (report.findings.into_iter().filter(|item| item.key == key).collect::<Vec<_>>(), report.notes.into_iter().filter(|item| item.key == key).collect::<Vec<_>>()),
        // A single source compares nothing - Purpose: That is fine for explain
        Err(error) if error.kind == ErrorKind::Configuration => (Vec::new(), Vec::new()),
        // Any other failure is passed on - Purpose: Nothing is hidden
        Err(error) => return Err(error),
    };
    // Tell whether the policy leaves the key out - Purpose: Then nothing about it was checked
    let ignored = policy.ignore_keys.iter().any(|pattern| settings_glob_matches(pattern, key));
    // Say so when the key is ignored - Purpose: A passing result must be explained
    if ignored { notes.push(Finding { key: key.to_string(), kind: "ignored_by_policy".to_string(), message: "the policy ignores this key, so nothing about it was checked".to_string(), declared: None, resolved: None, observed: Vec::new() }); }
    // Conditional block: a log was given but no pattern covers the key - Purpose: The value was not seen, so agreement must not be claimed
    if inputs.log.is_some() && !mapped && !ignored {
        // Build the item - Purpose: Same shape as other findings
        let item = Finding { key: key.to_string(), kind: "unobserved".to_string(), message: "no pattern was given for this key, so the log value was not checked".to_string(), declared: comparison_merge(&inputs.declared).get(key).map(|(name, entry)| comparison_shown(key, name, entry, policy)), resolved: resolved.clone(), observed: Vec::new() };
        // File it by the policy - Purpose: Finding or note
        match policy.unobserved { Strictness::Finding => findings.push(item), Strictness::Note => notes.push(item) }
    }
    // Return the view - Purpose: The verdict follows the findings of this key
    Ok(Explanation { schema_version: "1".to_string(), tool: env!("CARGO_PKG_NAME").to_string(), tool_version: env!("CARGO_PKG_VERSION").to_string(), verdict: comparison_verdict(&findings), key: key.to_string(), sources: comparison_sources(inputs), declared_occurrences, resolved, observed, log_mentions, findings, notes })
}
