// Import the serializer - Purpose: Errors are written as JSON
use serde::Serialize;

// Derive common behaviors - Purpose: Errors are compared in tests
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list of error kinds - Purpose: Each kind has one exit code
pub enum ErrorKind {
    // A bad option or rule table - Purpose: Exit code two
    Configuration,
    // A missing or unparseable input - Purpose: Exit code three
    Unreadable,
    // An unexpected failure - Purpose: Exit code four
    Internal,
}

// Derive common behaviors - Purpose: Errors are copied and printed
#[derive(Debug, Clone)]
// Define one error - Purpose: Carry the kind, a message and details
pub struct ScanError {
    // The kind - Purpose: Choose the exit code
    pub kind: ErrorKind,
    // The message - Purpose: Say what went wrong
    pub message: String,
    // The details - Purpose: List every individual problem
    pub details: Vec<String>,
}

// Define the outcome type - Purpose: Shorten signatures that can fail
pub type Outcome<T> = Result<T, ScanError>;

// Define a function called error_model_configuration - Purpose: Build a configuration or schema error
pub fn error_model_configuration(message: &str, details: Vec<String>) -> ScanError {
    // Return the error - Purpose: Carry the text to the caller
    ScanError { kind: ErrorKind::Configuration, message: message.to_string(), details }
}

// Define a function called error_model_unreadable - Purpose: Build an unreadable input error
pub fn error_model_unreadable(message: &str) -> ScanError {
    // Return the error - Purpose: Carry the text to the caller
    ScanError { kind: ErrorKind::Unreadable, message: message.to_string(), details: Vec::new() }
}

// Define a function called error_model_exit_code - Purpose: Map each kind to its documented exit code
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: One table in one place
    match kind {
        // Configuration - Purpose: Documented as two
        ErrorKind::Configuration => 2,
        // Unreadable - Purpose: Documented as three
        ErrorKind::Unreadable => 3,
        // Internal - Purpose: Documented as four
        ErrorKind::Internal => 4,
    }
}

// Derive the serializer - Purpose: Write the published error shape
#[derive(Serialize)]
// Define the error response - Purpose: The JSON form of an error
struct ErrorResponse<'a> {
    // The code name - Purpose: Programs branch on it
    error_code: &'a str,
    // The message - Purpose: People read it
    message: &'a str,
    // The details - Purpose: Every problem found
    details: &'a [String],
}

// Define a function called error_model_response - Purpose: Render one error as a line of JSON
pub fn error_model_response(error: &ScanError) -> String {
    // Choose the code name - Purpose: Use whole words
    let error_code = match error.kind {
        // Configuration name - Purpose: Stable text
        ErrorKind::Configuration => "configuration_error",
        // Unreadable name - Purpose: Stable text
        ErrorKind::Unreadable => "unreadable_input",
        // Internal name - Purpose: Stable text
        ErrorKind::Internal => "internal_error",
    };
    // Serialize the response - Purpose: Quoting is handled by the library
    serde_json::to_string(&ErrorResponse { error_code, message: &error.message, details: &error.details }).unwrap_or_else(|_| "{\"error_code\":\"internal_error\"}".to_string())
}
