// Define the constant called LARGEST_EXPONENT - Purpose: Keep power of ten arithmetic far from overflow
const LARGEST_EXPONENT: i64 = 1_000_000;

// Define a function called number_normalize with a text - Purpose: Give every spelling of one number the same canonical text, with no rounding
pub fn number_normalize(text: &str) -> Option<String> {
    // Split off the sign - Purpose: Handle it apart from the digits
    let (negative, body) = match text.strip_prefix('-') { Some(rest) => (true, rest), None => (false, text.strip_prefix('+').unwrap_or(text)) };
    // Refuse misplaced grouping marks - Purpose: An underscore must sit between two digits or letters
    if body.starts_with('_') || body.ends_with('_') || body.contains("__") || body.contains("_.") || body.contains("._") { return None; }
    // Remove grouping marks - Purpose: TOML writes large numbers with underscores
    let plain = body.replace('_', "");
    // Read other bases first - Purpose: Hexadecimal, octal and binary whole numbers
    for (prefix, base) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        // Conditional block: the prefix is present - Purpose: Convert to decimal and normalize again
        if let Some(digits) = plain.strip_prefix(prefix) {
            // Refuse a second sign - Purpose: The parser would otherwise accept it
            if digits.starts_with(['+', '-']) { return None; }
            // Convert the digits - Purpose: Values beyond one hundred twenty eight bits are not treated as numbers
            let value = u128::from_str_radix(digits, base).ok()?;
            // Return the decimal form with the sign - Purpose: One canonical shape
            return number_normalize(&format!("{}{value}", if negative { "-" } else { "" }));
        }
    }
    // Split off the exponent - Purpose: Scientific notation
    let (mantissa, exponent_text) = match plain.split_once(['e', 'E']) { Some((left, right)) => (left, Some(right)), None => (plain.as_str(), None) };
    // Read the exponent - Purpose: Absent means zero
    let exponent: i64 = match exponent_text { Some(part) => part.parse().ok()?, None => 0 };
    // Split the whole and fraction parts - Purpose: The decimal point sets the power of ten
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    // Require digits only and at least one - Purpose: Words are not numbers
    if (whole.is_empty() && fraction.is_empty()) || !whole.chars().chain(fraction.chars()).all(|c| c.is_ascii_digit()) { return None; }
    // Refuse huge exponents - Purpose: They are not real settings
    if exponent.unsigned_abs() > LARGEST_EXPONENT as u64 { return None; }
    // Join the digits - Purpose: One run of digits
    let joined = format!("{whole}{fraction}");
    // Drop leading zeros - Purpose: They carry no value
    let leading = joined.trim_start_matches('0');
    // Conditional block: nothing is left - Purpose: Every zero is the same, whatever its sign
    if leading.is_empty() { return Some("0".to_string()); }
    // Drop trailing zeros - Purpose: Move them into the power of ten
    let digits = leading.trim_end_matches('0');
    // Compute the power of ten - Purpose: Account for the fraction and the removed zeros
    let power = exponent - fraction.len() as i64 + (leading.len() - digits.len()) as i64;
    // Return the canonical text - Purpose: Sign, digits and power
    Some(format!("{}{digits}e{power}", if negative { "-" } else { "" }))
}

// Define a function called number_normalize_special with a text - Purpose: Recognize infinity and not-a-number as logs and TOML write them
pub fn number_normalize_special(text: &str) -> Option<String> {
    // Lower the case - Purpose: Python prints nan and inf, other tools print NaN and Infinity
    let lower = text.to_ascii_lowercase();
    // Split off the sign - Purpose: Negative infinity differs from infinity
    let (sign, rest) = match lower.strip_prefix('-') { Some(rest) => ("-", rest), None => ("", lower.strip_prefix('+').unwrap_or(&lower)) };
    // Match the word after one optional dot - Purpose: Only whole spellings count
    match format!("{sign}{}", rest.strip_prefix('.').unwrap_or(rest)).as_str() { "inf" | "infinity" => Some("inf".to_string()), "-inf" | "-infinity" => Some("-inf".to_string()), "nan" | "-nan" => Some("nan".to_string()), _ => None }
}
