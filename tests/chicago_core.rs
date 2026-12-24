// Import the comparison inputs and rules - Purpose: Test real parts working together
use effective_config_auditor::comparison::{comparison_compare, Inputs};
// Import the explanation view - Purpose: Test the one-key view
use effective_config_auditor::explanation::explanation_explain;
// Import the number normalizer - Purpose: Test exact decimal equality
use effective_config_auditor::number::number_normalize;
// Import the report type - Purpose: Read findings
use effective_config_auditor::report::Report;
// Import the settings parsers - Purpose: Build key maps and policies from text
use effective_config_auditor::settings::{settings_glob_matches, settings_parse_key_map, settings_parse_policy, settings_parse_read_keys};
// Import the file reader - Purpose: Build flat documents from text
use effective_config_auditor::settings_file::settings_file_read;
// Import the error kinds - Purpose: Check which failure happened
use effective_config_auditor::error_model::ErrorKind;

// Define a function called document with a name and text - Purpose: Read one configuration document for a test
fn document(name: &str, text: &str) -> (String, effective_config_auditor::flattening::FlatDocument) {
    // Return the name and the flat document - Purpose: The shape the comparison takes
    (name.to_string(), settings_file_read(name, text.as_bytes()).unwrap())
}

// Define a function called kinds with a report - Purpose: Summarize findings as key and kind pairs
fn kinds(report: &Report) -> Vec<String> {
    // Join each key and kind - Purpose: Compact expectations
    report.findings.iter().map(|finding| format!("{}:{}", finding.key, finding.kind)).collect()
}

// Define a function called three_way with declared, resolved, log and policy texts - Purpose: Run the common three-way shape
fn three_way(declared: &str, resolved: &str, log: &str, policy: &str) -> Report {
    // Build the key map - Purpose: Read the learning rate from the log
    let key_map = settings_parse_key_map(br#"{"keys":{"optimizer.learning_rate":"lr=([0-9.eE+-]+)"}}"#).unwrap();
    // Build the inputs - Purpose: One declared, one resolved, one log
    let inputs = Inputs { declared: vec![document("config.yaml", declared)], resolved: Some(document("resolved.json", resolved)), log: Some(("run.log".to_string(), log.to_string())), key_map: Some(key_map), policy: settings_parse_policy(policy.as_bytes()).unwrap(), read_keys: None };
    // Compare - Purpose: Return the report
    comparison_compare(&inputs).unwrap()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for number spellings - Purpose: 0.10 and 0.1 are the same setting
fn chicago_numbers_are_compared_exactly() {
    // Check equal spellings - Purpose: Formatting is harmless
    assert_eq!(number_normalize("0.10"), number_normalize("1e-1"));
    // Check integer and decimal forms - Purpose: 100 and 1.0e2 agree
    assert_eq!(number_normalize("100"), number_normalize("1.0e2"));
    // Check zero forms - Purpose: Negative zero is zero
    assert_eq!(number_normalize("-0.000"), number_normalize("0"));
    // Check hexadecimal and grouped digits - Purpose: Other notations of whole numbers agree
    assert_eq!(number_normalize("0x10"), number_normalize("1_6"));
    // Check that close values differ - Purpose: No rounding is allowed
    assert_ne!(number_normalize("0.1"), number_normalize("0.1000000000000000000001"));
    // Check that words are not numbers - Purpose: Text stays text
    assert_eq!(number_normalize("adam"), None);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for flattening - Purpose: Keys, list items and lines are kept
fn chicago_flattening_keeps_keys_and_lines() {
    // Read a nested file - Purpose: Common configuration shape
    let flat = document("a.yaml", "optimizer:\n  learning_rate: 0.01\nlayers: [8, 16]\nempty: {}\n").1;
    // Check the line of the nested key - Purpose: Findings name lines
    assert_eq!(flat["optimizer.learning_rate"].line, 2);
    // Check the list item key - Purpose: Items are numbered in brackets
    assert_eq!(flat["layers[1]"].value.text, "16");
    // Check the empty map - Purpose: An empty map is still a setting
    assert_eq!(flat["empty"].value.text, "{}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for three formats - Purpose: The same settings read the same way
fn chicago_three_formats_agree() {
    // Read the YAML form - Purpose: First format
    let yaml = document("a.yaml", "a:\n  b: 16\n  c: true\n  d: text\n").1;
    // Read the JSON form - Purpose: Second format
    let json = document("a.json", "{\"a\":{\"b\":16,\"c\":true,\"d\":\"text\"}}").1;
    // Read the TOML form - Purpose: Third format
    let toml = document("a.toml", "[a]\nb = 0x10\nc = true\nd = \"text\"\n").1;
    // Compare the values of each key - Purpose: Format must not change meaning
    assert!(yaml.iter().all(|(key, entry)| entry.value.canonical == json[key].value.canonical && entry.value.canonical == toml[key].value.canonical));
    // Check the TOML line number - Purpose: Lines are kept for TOML too
    assert_eq!(toml["a.d"].line, 4);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for ambiguous files - Purpose: Guessing is refused
fn chicago_ambiguous_files_are_refused() {
    // List each bad file - Purpose: One rule per entry
    let cases = [("a.json", "{\"a\":1,\"a\":2}"), ("a.yaml", "a: 1\na: 2\n"), ("a.toml", "a = 1\na = 2\n"), ("a.json", "{\"a.b\":1,\"a\":{\"b\":2}}"), ("a.yaml", "x: &x {a: 1}\ny:\n  <<: *x\n"), ("a.yaml", "a: !!str 1\n"), ("a.yaml", "a: 1\n---\nb: 2\n"), ("a.json", "{\"a\":1"), ("a.ini", "a=1"), ("a.json", "[1]")];
    // Check every case - Purpose: All are configuration errors
    for (name, text) in cases { assert_eq!(settings_file_read(name, text.as_bytes()).unwrap_err().kind, ErrorKind::Configuration, "{name} {text}"); }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for alias growth - Purpose: A tiny file cannot explode
fn chicago_alias_bomb_is_refused() {
    // Build nested aliases - Purpose: Each level multiplies the one before
    let mut text = String::from("a0: &a0 [1,1,1,1,1,1,1,1,1,1]\n");
    // Add nine levels - Purpose: Ten to the tenth items if expanded
    for level in 1..10 { text.push_str(&format!("a{level}: &a{level} [{}]\n", vec![format!("*a{}", level - 1); 10].join(","))); }
    // Expect refusal - Purpose: The node limit holds
    assert_eq!(settings_file_read("a.yaml", text.as_bytes()).unwrap_err().kind, ErrorKind::Configuration);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for the headline case - Purpose: The log recorded the file value while the job used another
fn chicago_log_recorded_the_file_value() {
    // Compare the three sources - Purpose: File 0.01, resolved 0.1, log 0.01
    let report = three_way("optimizer:\n  learning_rate: 0.01\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "start\nlr=0.01\n", "{}");
    // Check both findings - Purpose: The override and the wrong log are named
    assert_eq!(kinds(&report), ["optimizer.learning_rate:declared_differs_from_resolved", "optimizer.learning_rate:observed_differs"]);
    // Check the log line - Purpose: The reader can find the value
    assert_eq!(report.findings[1].observed[0].line, 2);
    // Check the verdict - Purpose: Findings mean disagreement
    assert_eq!(report.verdict, "disagree");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for agreement - Purpose: Harmless spellings pass
fn chicago_equal_values_agree() {
    // Compare the three sources - Purpose: Same value written three ways
    let report = three_way("optimizer:\n  learning_rate: 0.10\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "lr=1e-1\n", "{}");
    // Check the verdict - Purpose: Nothing differs
    assert_eq!((report.verdict.as_str(), report.findings.len(), report.keys_compared, report.keys_checked_in_log), ("agree", 0, 1, 1));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for allowed overrides - Purpose: An expected override is a note but the log is still checked
fn chicago_allowed_override_still_checks_the_log() {
    // Compare with the override allowed - Purpose: The log still shows the file value
    let report = three_way("optimizer:\n  learning_rate: 0.01\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "lr=0.01\n", r#"{"allowed_overrides":["optimizer.*"]}"#);
    // Check the finding - Purpose: Only the log mismatch fails
    assert_eq!(kinds(&report), ["optimizer.learning_rate:observed_differs"]);
    // Check the note - Purpose: The override stays visible
    assert_eq!(report.notes[0].kind, "allowed_override");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for unobserved values - Purpose: No match is never agreement
fn chicago_unobserved_is_not_agreement() {
    // Compare with a log that shows nothing - Purpose: Default behaviour
    let report = three_way("optimizer:\n  learning_rate: 0.1\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "nothing here\n", "{}");
    // Check the finding - Purpose: It fails closed
    assert_eq!(kinds(&report), ["optimizer.learning_rate:unobserved"]);
    // Compare with the relaxed policy - Purpose: The user may only report it
    let relaxed = three_way("optimizer:\n  learning_rate: 0.1\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "nothing\n", r#"{"unobserved":"note"}"#);
    // Check the note - Purpose: Still visible
    assert_eq!((relaxed.findings.len(), relaxed.notes[0].kind.as_str(), relaxed.keys_checked_in_log), (0, "unobserved", 0));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for repeated log values - Purpose: Changing values are reported and the policy may choose one
fn chicago_conflicting_observations_follow_the_policy() {
    // Keep one pair of files - Purpose: Only the policy changes
    let (declared, resolved, log) = ("optimizer:\n  learning_rate: 0.1\n", "{\"optimizer\":{\"learning_rate\":0.1}}", "lr=0.1\nlr=0.05\nlr=0.10\n");
    // Check the default - Purpose: Both problems are named
    assert_eq!(kinds(&three_way(declared, resolved, log, "{}")), ["optimizer.learning_rate:conflicting_observations", "optimizer.learning_rate:observed_differs"]);
    // Check the first choice - Purpose: Only the first line counts
    assert!(three_way(declared, resolved, log, r#"{"log_occurrence":"first"}"#).findings.is_empty());
    // Check the last choice - Purpose: Only the last line counts
    assert!(three_way(declared, resolved, log, r#"{"log_occurrence":"last"}"#).findings.is_empty());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for missing and extra keys - Purpose: Lost settings fail and defaults are notes
fn chicago_missing_added_and_list_items() {
    // Build inputs without a log - Purpose: Two-way comparison
    let mut inputs = Inputs { declared: vec![document("c.yaml", "seed: 1\nlayers: [8]\n")], resolved: Some(document("r.json", "{\"layers\":[8,9],\"dropout\":0.5}")), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Compare with defaults - Purpose: Default policy
    let report = comparison_compare(&inputs).unwrap();
    // Check the findings - Purpose: A grown list and a lost key fail
    assert_eq!(kinds(&report), ["layers[1]:added_list_item", "seed:missing_from_resolved"]);
    // Check the note - Purpose: A new default is only noted
    assert_eq!((report.notes[0].key.as_str(), report.notes[0].kind.as_str()), ("dropout", "added_by_resolved"));
    // Make resolved only keys fail - Purpose: Strict policy
    inputs.policy = settings_parse_policy(br#"{"resolved_only":"finding","ignore_keys":["seed","layers*"]}"#).unwrap();
    // Check the strict result - Purpose: Ignored keys stay out
    assert_eq!(kinds(&comparison_compare(&inputs).unwrap()), ["dropout:added_by_resolved"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for layered files - Purpose: A later declared file overrides an earlier one
fn chicago_later_declared_file_wins() {
    // Build two declared files - Purpose: Base and override
    let inputs = Inputs { declared: vec![document("base.yaml", "lr: 0.01\nnet: {width: 4}\n"), document("over.yaml", "lr: 0.1\nnet: none\n")], resolved: Some(document("r.json", "{\"lr\":0.1,\"net\":\"none\"}")), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Check agreement - Purpose: The merged result matches
    assert!(comparison_compare(&inputs).unwrap().findings.is_empty());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for text and number - Purpose: Between files the type matters
fn chicago_type_difference_is_found() {
    // Build a quoted and a plain value - Purpose: Common dump mistake
    let inputs = Inputs { declared: vec![document("c.yaml", "lr: \"0.1\"\n")], resolved: Some(document("r.json", "{\"lr\":0.1}")), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Check the finding - Purpose: Text is not a number
    assert_eq!(kinds(&comparison_compare(&inputs).unwrap()), ["lr:declared_differs_from_resolved"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for unread settings - Purpose: Declared keys the job never read fail
fn chicago_declared_never_read() {
    // Build inputs with a read list - Purpose: The parent net covers its children
    let inputs = Inputs { declared: vec![document("c.yaml", "lr: 0.1\nwarmup_steps: 5\nnet: {width: 4}\n")], resolved: Some(document("r.json", "{\"lr\":0.1,\"warmup_steps\":5,\"net\":{\"width\":4}}")), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: Some(settings_parse_read_keys(br#"["lr","net"]"#).unwrap()) };
    // Check the finding - Purpose: Only the unused key is named
    assert_eq!(kinds(&comparison_compare(&inputs).unwrap()), ["warmup_steps:declared_never_read"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for stale logs - Purpose: A log from another run is named
fn chicago_stale_log_is_found() {
    // Build a key map with a run identifier - Purpose: Check which run wrote the log
    let key_map = settings_parse_key_map(br#"{"keys":{"lr":"lr=(\\S+)"},"run_identifier":{"key":"run_name","pattern":"run=(\\S+)"}}"#).unwrap();
    // Build the inputs - Purpose: The log names an older run
    let inputs = Inputs { declared: vec![], resolved: Some(document("r.json", "{\"lr\":0.1,\"run_name\":\"b\"}")), log: Some(("run.log".to_string(), "run=a lr=0.1\n".to_string())), key_map: Some(key_map), policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Check the finding - Purpose: The stale log fails
    assert_eq!(kinds(&comparison_compare(&inputs).unwrap()), ["run_name:stale_log"]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for masking - Purpose: Secrets are compared but never shown
fn chicago_secrets_are_masked() {
    // Build differing secrets - Purpose: One default pattern and one policy pattern
    let inputs = Inputs { declared: vec![document("c.yaml", "api_key: aaa\nowner: bbb\nmax_tokens: 5\n")], resolved: Some(document("r.json", "{\"api_key\":\"ccc\",\"owner\":\"ddd\",\"max_tokens\":6}")), log: None, key_map: None, policy: settings_parse_policy(br#"{"mask_keys":["owner"]}"#).unwrap(), read_keys: None };
    // Compare - Purpose: All three differ
    let report = comparison_compare(&inputs).unwrap();
    // Serialize the report - Purpose: Check every byte that leaves
    let text = serde_json::to_string(&report).unwrap();
    // Check that no secret appears - Purpose: Masking holds
    assert!(!["aaa", "ccc", "bbb", "ddd"].iter().any(|secret| text.contains(secret)));
    // Check that token counts are not masked - Purpose: max_tokens is not a secret
    assert_eq!((report.findings.len(), report.findings[1].declared.as_ref().unwrap().value.as_str()), (3, "5"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for explain - Purpose: One key shows every place it appears
fn chicago_explain_shows_every_occurrence() {
    // Build two declared files and a log - Purpose: No pattern is given
    let inputs = Inputs { declared: vec![document("base.yaml", "lr: 0.01\n"), document("over.yaml", "lr: 0.1\n")], resolved: None, log: Some(("run.log".to_string(), "a\nlr is 0.1\n".to_string())), key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Explain the key - Purpose: Gather the view
    let view = explanation_explain(&inputs, "lr").unwrap();
    // Check occurrences and mentions - Purpose: Mentions are line numbers only
    assert_eq!((view.declared_occurrences.len(), view.log_mentions.clone(), view.verdict.as_str(), view.findings[0].kind.as_str()), (2, vec![2], "disagree", "unobserved"));
    // Explain a key that does not exist - Purpose: A typing mistake is an error
    assert_eq!(explanation_explain(&inputs, "nothing").unwrap_err().kind, ErrorKind::Configuration);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for bad settings files - Purpose: Mistakes in the rules are refused
fn chicago_bad_settings_are_refused() {
    // Check unknown fields - Purpose: A misspelled rule must not be ignored
    assert!(settings_parse_policy(br#"{"ignored_keys":[]}"#).is_err());
    // Check repeated keys - Purpose: A repeated rule is ambiguous
    assert!(settings_parse_policy(br#"{"unobserved":"note","unobserved":"finding"}"#).is_err());
    // Check a pattern without a group - Purpose: The value must be marked
    assert!(settings_parse_key_map(br#"{"keys":{"lr":"lr=.*"}}"#).is_err());
    // Check two groups - Purpose: Exactly one value
    assert!(settings_parse_key_map(br#"{"keys":{"lr":"(a)(b)"}}"#).is_err());
    // Check a broken pattern - Purpose: The error names the key
    assert!(settings_parse_key_map(br#"{"keys":{"lr":"("}}"#).unwrap_err().message.contains("lr"));
    // Check the glob rule - Purpose: The star matches any run of characters
    assert!(settings_glob_matches("a.*.c", "a.b.c") && !settings_glob_matches("a.*.c", "a.b.d") && settings_glob_matches("*", ""));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for hostile shapes - Purpose: Deep nesting and long repeated paths are refused and do not crash
fn chicago_hostile_shapes_are_refused() {
    // Build very deep documents for each format - Purpose: A recursive reader would overflow its stack
    let deep = "[".repeat(200_000);
    // Check each format - Purpose: A clean configuration error
    for (name, text) in [("a.json", format!("{{\"a\":{deep}")), ("a.yaml", format!("a: {deep}")), ("a.toml", format!("a = {deep}"))] { assert_eq!(settings_file_read(name, text.as_bytes()).unwrap_err().kind, ErrorKind::Configuration, "{name}"); }
    // Build a long name over many children - Purpose: Every child repeats the whole path
    let long = format!("{}:\n{}", "k".repeat(100_000), (0..100).map(|index| format!("  c{index}: 1\n")).collect::<String>());
    // Check refusal - Purpose: Paths are bounded
    assert!(settings_file_read("a.yaml", long.as_bytes()).is_err());
    // Build many aliases of one long text - Purpose: Few nodes but many bytes
    let aliases = format!("a: &a {}\nb: [{}]\n", "x".repeat(100_000), vec!["*a"; 1000].join(","));
    // Check refusal - Purpose: Bytes are bounded too
    assert!(settings_file_read("a.yaml", aliases.as_bytes()).is_err());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for speed with large layered files - Purpose: Merging and reading lists must not grow with the square of the size
fn chicago_large_inputs_finish_quickly() {
    // Build two large declared layers and a dump - Purpose: Many keys and many list items
    let base: String = (0..15_000).map(|index| format!("a{index}: {index}\n")).collect::<String>() + &format!("list: [{}]\n", vec!["1"; 15_000].join(","));
    // Build the dump with a longer list - Purpose: Exercise the new item rule
    let dump = base.replace(&format!("list: [{}]", vec!["1"; 15_000].join(",")), &format!("list: [{}]", vec!["1"; 30_000].join(",")));
    // Build the inputs with a long read list - Purpose: Exercise the read rule
    let inputs = Inputs { declared: vec![document("a.yaml", &base), document("b.yaml", &base)], resolved: Some(document("r.yaml", &dump)), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: Some((0..15_000).map(|index| format!("z{index}")).collect()) };
    // Start the clock - Purpose: Measure the comparison
    let start = std::time::Instant::now();
    // Compare - Purpose: Must finish
    let report = comparison_compare(&inputs).unwrap();
    // Check the time and the count - Purpose: Far below what a square rule would take
    assert!(start.elapsed().as_secs() < 5 && report.findings.len() == 45_000, "{:?} {}", start.elapsed(), report.findings.len());
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for silent agreement - Purpose: A log that shows nothing must never give agree when it is the only second source
fn chicago_nothing_seen_is_never_agreement() {
    // Build a declared file and an empty log with unobserved as a note - Purpose: Nothing at all gets checked
    let inputs = Inputs { declared: vec![document("c.yaml", "lr: 1\n")], resolved: None, log: Some(("run.log".into(), "nothing".into())), key_map: Some(settings_parse_key_map(br#"{"keys":{"lr":"lr=(\\S+)"}}"#).unwrap()), policy: settings_parse_policy(br#"{"unobserved":"note"}"#).unwrap(), read_keys: None };
    // Expect refusal - Purpose: Fail closed
    assert_eq!(comparison_compare(&inputs).unwrap_err().kind, ErrorKind::Configuration);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for long log values - Purpose: A long text that matches must not be reported as different
fn chicago_long_log_values_compare_whole() {
    // Build a long path value - Purpose: Longer than what a report shows
    let long = "p".repeat(900);
    // Build the inputs - Purpose: The log prints the same value
    let inputs = Inputs { declared: vec![document("c.yaml", &format!("path: {long}\n"))], resolved: None, log: Some(("run.log".into(), format!("path={long}\n"))), key_map: Some(settings_parse_key_map(br#"{"keys":{"path":"path=(\\S+)"}}"#).unwrap()), policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Compare - Purpose: They agree
    let report = comparison_compare(&inputs).unwrap();
    // Check agreement - Purpose: No false difference
    assert_eq!(report.verdict, "agree");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for explain corners - Purpose: The run identifier is shown, an ignored key is said to be ignored, and plural secret words are masked
fn chicago_explain_corners() {
    // Build the inputs - Purpose: One stale identifier, one ignored key, one plural secret
    let inputs = Inputs { declared: vec![document("c.yaml", "run_name: b\nskip: 1\nsecrets:\n  one: hidden\n")], resolved: None, log: Some(("run.log".into(), "run=a\n".into())), key_map: Some(settings_parse_key_map(br#"{"run_identifier":{"key":"run_name","pattern":"run=(\\S+)"}}"#).unwrap()), policy: settings_parse_policy(br#"{"ignore_keys":["skip"]}"#).unwrap(), read_keys: None };
    // Check the identifier view - Purpose: The observed value appears
    assert_eq!(explanation_explain(&inputs, "run_name").unwrap().observed[0].value, "a");
    // Check the ignored note - Purpose: Passing must be explained
    assert_eq!(explanation_explain(&inputs, "skip").unwrap().notes[0].kind, "ignored_by_policy");
    // Check the masking - Purpose: A section called secrets hides its members
    assert_eq!(explanation_explain(&inputs, "secrets.one").unwrap().declared_occurrences[0].value, "masked");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define a test for an empty map in a later layer - Purpose: Layering merges maps, so an empty map removes nothing
fn chicago_later_empty_map_removes_nothing() {
    // Build two layers and the merged dump - Purpose: The second layer names the section and sets nothing
    let inputs = Inputs { declared: vec![document("base.yaml", "net: {width: 4}\nextra: 1\n"), document("over.yaml", "net: {}\n")], resolved: Some(document("r.json", "{\"net\":{\"width\":4},\"extra\":1}")), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
    // Check agreement - Purpose: The merged section is intact
    assert_eq!(comparison_compare(&inputs).unwrap().verdict, "agree");
}
