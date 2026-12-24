//! Conformance cases: folders of arguments, expected exit code and expected output, and schema checks.
// Import file and process tools - Purpose: Run the real program
use std::{fs, path::Path, process::Command};

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The language neutral contract
fn every_conformance_case_and_schema_holds() {
    // Find the repository - Purpose: Cases use relative paths
    let root = env!("CARGO_MANIFEST_DIR");
    // Read the report schema - Purpose: Published contract
    let report_schema: serde_json::Value = serde_json::from_str(&fs::read_to_string(format!("{root}/schemas/report.schema.json")).unwrap()).unwrap();
    // Compile it - Purpose: Reuse
    let validator = jsonschema::validator_for(&report_schema).unwrap();
    // List the cases - Purpose: Every folder
    let mut cases: Vec<_> = fs::read_dir(format!("{root}/conformance/cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Expect a real suite - Purpose: Guard against an empty folder
    assert!(cases.len() >= 8);
    // Loop over cases - Purpose: Each must match
    for case in cases {
        // Read one case file - Purpose: Helper
        let read = |name: &str| fs::read_to_string(case.join(name)).unwrap();
        // Read arguments - Purpose: One per line
        let arguments = read("arguments.txt");
        // Run the program - Purpose: Act
        let result = Command::new(env!("CARGO_BIN_EXE_distributed_training_config_checker")).current_dir(Path::new(root)).args(arguments.lines()).output().unwrap();
        // Decode output - Purpose: Text
        let output = String::from_utf8(result.stdout).unwrap();
        // Expect the code - Purpose: Contract
        assert_eq!(result.status.code().unwrap().to_string(), read("expected_exit_code.txt").trim(), "{}", case.display());
        // Expect the bytes - Purpose: Contract
        assert_eq!(output, read("expected_output.txt"), "{}", case.display());
        // Conditional block: JSON reports - Purpose: Check the schema
        if let Ok(report) = serde_json::from_str::<serde_json::Value>(&output) {
            // Expect validity - Purpose: Contract
            assert!(validator.is_valid(&report), "{}", case.display());
        // End - Purpose: End
        }
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Input schemas
fn published_input_schemas_accept_the_examples_and_refuse_unknown_keys() {
    // Find the repository - Purpose: Relative paths
    let root = env!("CARGO_MANIFEST_DIR");
    // Load JSON - Purpose: Helper
    let load = |name: &str| serde_json::from_str::<serde_json::Value>(&fs::read_to_string(format!("{root}/{name}")).unwrap()).unwrap();
    // Pairs - Purpose: Schema and example
    for (schema, example) in [("schemas/job_spec.schema.json", "conformance/inputs/job_spec.json"), ("schemas/policy.schema.json", "conformance/inputs/policy.json"), ("schemas/tf_config.schema.json", "conformance/inputs/tf_config_good.json")] {
        // Compile - Purpose: Reuse
        let validator = jsonschema::validator_for(&load(schema)).unwrap();
        // Expect validity - Purpose: Contract
        assert!(validator.is_valid(&load(example)), "{example}");
        // Expect refusal - Purpose: Strict
        assert!(!validator.is_valid(&serde_json::json!({"colour": "red"})), "{schema}");
    // End - Purpose: End
    }
// End - Purpose: End
}
