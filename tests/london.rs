//! London School tests: the conversation between the core and storage.
// Use the shared helpers - Purpose: The fake lives there
mod common;
// Import the runner - Purpose: Short name
use common::run;

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Order and limits
fn core_reads_policy_then_inputs_then_code_with_limits() {
    // Run - Purpose: Act
    let (_, storage) = run(&[("j", "world_size: 1\n"), ("p", "{}"), ("c.py", "x = 1\n")], &["check", "--input", "j", "--code", "c.py", "--policy", "p"]);
    // Expect the conversation - Purpose: Nothing else touched
    assert_eq!(*storage.calls.borrow(), ["read p 4194304", "read j 4194304", "read c.py 4194304"]);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Output file
fn report_is_written_through_storage() {
    // Run - Purpose: Act
    let (execution, storage) = run(&[("j", "world_size: 1\n")], &["check", "--input", "j", "--output_file", "s3://bucket/report.json"]);
    // Expect the write - Purpose: Through the adapter
    assert!(storage.calls.borrow().contains(&"write s3://bucket/report.json".to_string()));
    // Expect silence - Purpose: The report went to the file
    assert!(execution.output.is_empty());
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Limit before reading
fn too_many_inputs_touch_no_storage() {
    // Start the command - Purpose: Arrange
    let mut arguments = vec!["check"];
    // Loop sixty five times - Purpose: One past the limit
    for _ in 0..65 {
        // Add one input - Purpose: Arrange
        arguments.extend(["--input", "j"]);
    // End - Purpose: End
    }
    // Run - Purpose: Act
    let (execution, storage) = run(&[("j", "world_size: 1\n")], &arguments);
    // Expect refusal - Purpose: Contract
    assert_eq!(execution.exit_code, 2);
    // Expect no reads - Purpose: Refused first
    assert!(storage.calls.borrow().is_empty());
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Missing input
fn unreadable_location_gives_three_and_writes_nothing() {
    // Run - Purpose: Act
    let (execution, storage) = run(&[], &["check", "--input", "missing", "--output_file", "r"]);
    // Expect unreadable - Purpose: Contract
    assert_eq!(execution.exit_code, 3);
    // Expect one call - Purpose: No write after failure
    assert_eq!(storage.calls.borrow().len(), 1);
// End - Purpose: End
}
