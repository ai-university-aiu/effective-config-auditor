// Import the policy and the glob rule - Purpose: The user may mask more keys
use crate::settings::{settings_glob_matches, Policy};

// Define the constant called MASKED - Purpose: What is shown instead of a secret
pub const MASKED: &str = "masked";

// Define a function called mask_looks_secret with a key - Purpose: Recognize keys that usually hold secrets
pub fn mask_looks_secret(key: &str) -> bool {
    // Split the key into lower case words - Purpose: max_tokens must not count as token
    let words: Vec<String> = key.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
    // Look at every word with the one before it - Purpose: Some secrets take two words
    (0..words.len()).any(|index| {
        // Name the word before - Purpose: Empty at the start
        let before = if index == 0 { "" } else { words[index - 1].as_str() };
        // Choose by the word - Purpose: Tokenizer settings such as eos_token are not secrets
        match words[index].as_str() { "password" | "passwords" | "passwd" | "passphrase" | "secret" | "secrets" | "credential" | "credentials" | "apikey" => true, "token" => !matches!(before, "bos" | "eos" | "pad" | "unk" | "sep" | "cls" | "mask" | "special"), "key" => matches!(before, "api" | "access" | "private"), _ => false }
    })
}

// Define a function called mask_applies with a key and a policy - Purpose: Decide whether to hide a value
pub fn mask_applies(key: &str, policy: &Policy) -> bool {
    // Hide by default rule or by policy - Purpose: Either is enough
    (policy.mask_secrets && mask_looks_secret(key)) || policy.mask_keys.iter().any(|pattern| settings_glob_matches(pattern, key))
}
