// Import the comparison - Purpose: Check properties of whole comparisons
use effective_config_auditor::comparison::{comparison_compare, Inputs};
// Import the normalizer - Purpose: Check number equality
use effective_config_auditor::number::number_normalize;
// Import the settings parsers - Purpose: Default policy
use effective_config_auditor::settings::settings_parse_policy;
// Import the file reader - Purpose: Read generated documents
use effective_config_auditor::settings_file::settings_file_read;
// Import the property testing pieces - Purpose: Generate many inputs
use proptest::prelude::*;
// Import the ordered map - Purpose: Generate flat settings
use std::collections::BTreeMap;

// Generate the property tests - Purpose: Each runs many cases
proptest! {
    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define a property for spellings - Purpose: Moving the decimal point with the exponent keeps the value
    fn property_exponent_spelling_keeps_the_value(digits in 1u64..1_000_000_000, shift in 0u32..9) {
        // Build the shifted spelling - Purpose: The same number with a trailing zero run and a negative exponent
        let spelled = format!("{digits}{}e-{shift}", "0".repeat(shift as usize));
        // Check equality - Purpose: Both mean the same
        prop_assert_eq!(number_normalize(&spelled), number_normalize(&digits.to_string()));
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define a property for self agreement - Purpose: A file always agrees with its JSON twin written as YAML
    fn property_json_and_yaml_forms_agree(settings in proptest::collection::btree_map("[a-z]{1,6}", -1000i64..1000, 1..8)) {
        // Cast to the known type - Purpose: Help type inference
        let settings: BTreeMap<String, i64> = settings;
        // Write the JSON form - Purpose: Quoted keys are safe
        let json = serde_json::to_string(&settings).unwrap();
        // Write the YAML form with quoted keys - Purpose: Words such as true stay text keys
        let yaml: String = settings.iter().map(|(key, value)| format!("\"{key}\": {value}\n")).collect();
        // Build the inputs - Purpose: Compare the two forms
        let inputs = Inputs { declared: vec![("a.yaml".into(), settings_file_read("a.yaml", yaml.as_bytes()).unwrap())], resolved: Some(("b.json".into(), settings_file_read("b.json", json.as_bytes()).unwrap())), log: None, key_map: None, policy: settings_parse_policy(b"{}").unwrap(), read_keys: None };
        // Check agreement - Purpose: No findings and no notes
        let report = comparison_compare(&inputs).unwrap();
        // Assert the count - Purpose: Every key was compared
        prop_assert_eq!((report.findings.len(), report.notes.len(), report.keys_compared), (0, 0, settings.len()));
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define a property for arbitrary bytes - Purpose: No input crashes a reader
    fn property_readers_never_crash(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        // Try every format - Purpose: Success or error are both fine
        for name in ["a.json", "a.yaml", "a.toml"] { let _ = settings_file_read(name, &bytes); }
    }

    // Mark as a test - Purpose: Run under the test harness
    #[test]
    // Define a property for structured noise - Purpose: Punctuation heavy text reaches deeper paths
    fn property_readers_survive_punctuation(text in "[\\[\\]{}:,\"'&*#\\-a0-9. =\\n\\\\u]{0,200}") {
        // Try every format - Purpose: No crash
        for name in ["a.json", "a.yaml", "a.toml"] { let _ = settings_file_read(name, text.as_bytes()); }
    }
}
