//! Property tests: many generated topologies.
// Use the shared helpers - Purpose: The fake lives there
mod common;
// Import helpers - Purpose: Short names
use common::{run, status};
// Import the property test tools - Purpose: Generate inputs
use proptest::prelude::*;

// Generate cases - Purpose: Many topologies
proptest! {
    // Bound the cases - Purpose: Keep the run short
    #![proptest_config(ProptestConfig::with_cases(128))]
    // Mark a test - Purpose: Run by cargo
    #[test]
    // Define the property - Purpose: Arithmetic truth
    fn world_size_passes_exactly_when_it_is_the_product(nodes in 1u64..50, processes in 1u64..16, offset in 0u64..3) {
        // Build the job - Purpose: Arrange
        let job = format!("machine: {{node_count: {nodes}, processes_per_node: {processes}}}\nworld_size: {}\n", nodes * processes + offset);
        // Check - Purpose: Act
        let (execution, _) = run(&[("j", &job)], &["check", "--input", "j"]);
        // Expect the truth - Purpose: Property
        prop_assert_eq!(status(&execution, "world_size_matches"), if offset == 0 { "passed" } else { "failed" });
        // Expect the code - Purpose: Contract
        prop_assert_eq!(execution.exit_code, i32::from(offset != 0));
    // End - Purpose: End
    }

    // Mark a test - Purpose: Run by cargo
    #[test]
    // Define the property - Purpose: Range truth
    fn index_in_range_exactly_when_below_length(length in 1usize..20, index in 0usize..25) {
        // Make addresses - Purpose: Distinct
        let addresses: Vec<String> = (0..length).map(|number| format!("\"h{number}:1\"")).collect();
        // Build TF_CONFIG - Purpose: Arrange
        let text = format!("{{\"cluster\":{{\"worker\":[{}]}},\"task\":{{\"type\":\"worker\",\"index\":{index}}}}}", addresses.join(","));
        // Check - Purpose: Act
        let (execution, _) = run(&[("t", &text)], &["check", "--input", "t"]);
        // Expect the truth - Purpose: Property
        prop_assert_eq!(status(&execution, "task_index_in_range"), if index < length { "passed" } else { "failed" });
    // End - Purpose: End
    }

    // Mark a test - Purpose: Run by cargo
    #[test]
    // Define the property - Purpose: Robustness
    fn arbitrary_text_never_panics_and_is_deterministic(text in "\\PC{0,200}", code in "\\PC{0,200}") {
        // Arbitrary files - Purpose: Arrange
        let files = [("j", text.as_str()), ("c", code.as_str())];
        // Check once - Purpose: Act
        let (first, _) = run(&files, &["check", "--input", "j", "--code", "c"]);
        // Check again - Purpose: Act
        let (second, _) = run(&files, &["check", "--input", "j", "--code", "c"]);
        // Expect a contract code - Purpose: Never an internal error
        prop_assert!((0..=3).contains(&first.exit_code));
        // Expect identical bytes - Purpose: Determinism
        prop_assert_eq!(first.output, second.output);
    // End - Purpose: End
    }
// End - Purpose: End
}
