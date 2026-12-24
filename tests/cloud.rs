//! Cloud adapter tests. Emulator tests run only when EMULATOR_TESTS is 1, and never contact a real cloud.
// Build only with the feature - Purpose: The default build has no cloud part
#![cfg(feature = "cloud_storage")]
// Import the adapter - Purpose: Under test
use distributed_training_config_checker::{cloud_storage::CloudStorage, command_line_run, storage_adapter::StorageAdapter};

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Refused early
fn malformed_cloud_addresses_are_unreadable_without_network() {
    // Loop over bad forms - Purpose: Each refused
    for location in ["gs://only-bucket", "s3:///object", "abfss://container/object", "abfss://@account.dfs.core.windows.net/x", "gs://bucket/"] {
        // Try to read - Purpose: Act
        let problem = CloudStorage.storage_adapter_read(location, 10).unwrap_err();
        // Expect unreadable - Purpose: Contract
        assert_eq!(problem.error_model_exit_code(), 3, "{location}: {}", problem.error_model_message());
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The open source path
fn local_paths_still_work_and_keep_the_limit() {
    // A local file - Purpose: Exists
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/inputs/job_spec.json");
    // Expect bytes - Purpose: Read
    assert!(!CloudStorage.storage_adapter_read(path, 100_000).unwrap().is_empty());
    // Expect refusal - Purpose: Limit kept
    assert!(CloudStorage.storage_adapter_read(path, 3).is_err());
// End - Purpose: End
}

// Define a function called round_trip with a prefix - Purpose: Write inputs, check them, write the report and read it back
fn round_trip(prefix: &str) {
    // Name the input - Purpose: In the emulator
    let input = format!("{prefix}/inputs/job.json");
    // Name the report - Purpose: In the emulator
    let report = format!("{prefix}/reports/report.json");
    // Upload the input - Purpose: Arrange
    CloudStorage.storage_adapter_write(&input, br#"{"machine":{"node_count":2,"processes_per_node":4},"world_size":9}"#).unwrap();
    // Build the command - Purpose: Cloud in and out
    let arguments: Vec<String> = ["check", "--input", &input, "--output_file", &report].iter().map(|text| text.to_string()).collect();
    // Run - Purpose: Act
    let execution = command_line_run(&CloudStorage, &arguments);
    // Expect the finding - Purpose: Nine is not eight
    assert_eq!(execution.exit_code, 1, "{}", execution.error);
    // Read the report back - Purpose: Verify the write
    let written = String::from_utf8(CloudStorage.storage_adapter_read(&report, 1_000_000).unwrap()).unwrap();
    // Expect content - Purpose: Round trip
    assert!(written.contains("world_size_matches"));
    // Expect refusal - Purpose: Limit kept in the cloud
    assert_eq!(CloudStorage.storage_adapter_read(&input, 5).unwrap_err().error_model_exit_code(), 3);
    // Expect unreadable - Purpose: Missing object
    assert_eq!(CloudStorage.storage_adapter_read(&format!("{prefix}/absent"), 5).unwrap_err().error_model_exit_code(), 3);
}

// Define a function called emulators_wanted - Purpose: Skip unless asked
fn emulators_wanted() -> bool {
    // Return the switch - Purpose: Opt in
    std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1")
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: moto
fn amazon_emulator_round_trip() {
    // Conditional block: opt in - Purpose: Needs a running emulator
    if emulators_wanted() {
        // Run the round trip - Purpose: Act
        round_trip("s3://distributed-training-config-checker-test");
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Azurite
fn azure_emulator_round_trip() {
    // Conditional block: opt in - Purpose: Needs a running emulator
    if emulators_wanted() {
        // Run the round trip - Purpose: Act
        round_trip("abfss://distributed-training-config-checker-test@devstoreaccount1.dfs.core.windows.net");
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: fake-gcs-server refuses this client's upload, so the object is put there by the runner
fn google_emulator_read() {
    // Conditional block: opt in - Purpose: Needs a running emulator
    if emulators_wanted() {
        // Check a stored object - Purpose: Act
        let execution = command_line_run(&CloudStorage, &["check".to_string(), "--input".to_string(), "gs://distributed-training-config-checker-test/inputs/job.json".to_string()]);
        // Expect the finding - Purpose: Read worked
        assert_eq!(execution.exit_code, 1, "{}", execution.error);
    // End - Purpose: End
    }
// End - Purpose: End
}
