// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug, Clone, Copy, PartialEq)]
// Define the enumeration called ErrorKind - Purpose: Name the three ways a command can fail
pub enum ErrorKind {
    // Variant for wrong settings, options or file contents - Purpose: Exit code two
    Configuration,
    // Variant for inputs or locations that cannot be read or written - Purpose: Exit code three
    Input,
    // Variant for faults inside the tool - Purpose: Exit code four
    Internal,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Debug)]
// Define the structure called ToolError - Purpose: Carry one failure to the command line
pub struct ToolError {
    // Field holding the kind - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // Field holding the plain message - Purpose: Tell the user what to repair
    pub message: String,
}

// Define the type called Outcome - Purpose: Shorten every fallible signature
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_exit_code with a kind - Purpose: Apply the exit code contract
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: Two, three or four
    match kind { ErrorKind::Configuration => 2, ErrorKind::Input => 3, ErrorKind::Internal => 4 }
}

// Define a function called error_model_kind_name with a kind - Purpose: Name the kind in the error object
pub fn error_model_kind_name(kind: ErrorKind) -> &'static str {
    // Choose by kind - Purpose: Stable words for programs
    match kind { ErrorKind::Configuration => "configuration", ErrorKind::Input => "unreadable_input", ErrorKind::Internal => "internal" }
}

// Define a function called error_model_configuration with a message - Purpose: Build a configuration or schema error
pub fn error_model_configuration(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code two
    ToolError { kind: ErrorKind::Configuration, message: message.to_string() }
}

// Define a function called error_model_input with a message - Purpose: Build an unreadable input error
pub fn error_model_input(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code three
    ToolError { kind: ErrorKind::Input, message: message.to_string() }
}

// Define a function called error_model_internal with a message - Purpose: Build an internal error
pub fn error_model_internal(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code four
    ToolError { kind: ErrorKind::Internal, message: message.to_string() }
}
