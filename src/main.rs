// Import the library entry point and local storage - Purpose: The program is a thin shell over the library
use distributed_training_config_checker::{command_line_run, default_storage};

// Define a function called main - Purpose: Run one command and exit with its contract code
fn main() {
    // Collect the arguments after the program name - Purpose: Hand them to the library
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Run the command against the default storage - Purpose: Get output, errors and exit code
    let execution = command_line_run(default_storage().as_ref(), &arguments);
    // Print the normal output - Purpose: Show the report
    print!("{}", execution.output);
    // Print the error output - Purpose: Show problems apart from the report
    eprint!("{}", execution.error);
    // Exit with the code - Purpose: Let a build job act as a gate
    std::process::exit(execution.exit_code);
}
