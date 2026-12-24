// Derive printing and comparison - Purpose: Tests compare errors
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the error kinds - Purpose: Each kind has its own exit code
pub enum CheckerError {
    // A bad setting or document - Purpose: Exit code two
    Configuration(String),
    // An input that cannot be read - Purpose: Exit code three
    Unreadable(String),
    // A defect inside the tool - Purpose: Exit code four
    Internal(String),
}

// Define the result alias called Outcome - Purpose: Every fallible function returns the same error type
pub type Outcome<T> = Result<T, CheckerError>;

// Add behavior to the error - Purpose: Map kinds to the command line contract
impl CheckerError {
    // Define a function called error_model_exit_code - Purpose: Give the exit code of an error
    pub fn error_model_exit_code(&self) -> i32 {
        // Match the kind - Purpose: One code per kind
        match self {
            // Configuration maps to two - Purpose: Follow the contract
            CheckerError::Configuration(_) => 2,
            // Unreadable maps to three - Purpose: Follow the contract
            CheckerError::Unreadable(_) => 3,
            // Internal maps to four - Purpose: Follow the contract
            CheckerError::Internal(_) => 4,
        }
    }

    // Define a function called error_model_message - Purpose: Give the text of an error
    pub fn error_model_message(&self) -> &str {
        // Match the kind - Purpose: Every kind carries its text
        match self {
            // Return the carried text - Purpose: Show it to the user
            CheckerError::Configuration(text) | CheckerError::Unreadable(text) | CheckerError::Internal(text) => text,
        }
    }
}
