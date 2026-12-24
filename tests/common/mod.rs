// Import the library - Purpose: Tests drive the public entry point
use distributed_training_config_checker::{command_line_run, error_model::{CheckerError, Outcome}, storage_adapter::StorageAdapter, Execution};
// Import interior mutability and maps - Purpose: The fake records its calls
use std::{cell::RefCell, collections::BTreeMap};

// Define the structure called MemoryStorage - Purpose: A stand in for storage that records the conversation
#[derive(Default)]
// Define the fields of the fake - Purpose: Files and recorded calls
pub struct MemoryStorage {
    // Field holding files - Purpose: Location to bytes
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field holding calls - Purpose: London School tests check them
    pub calls: RefCell<Vec<String>>,
}

// Implement the adapter - Purpose: Let the core talk to the fake
impl StorageAdapter for MemoryStorage {
    // Define reading - Purpose: Record and return
    fn storage_adapter_read(&self, location: &str, maximum_bytes: usize) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Tests check the limit that was asked for
        self.calls.borrow_mut().push(format!("read {location} {maximum_bytes}"));
        // Return the bytes or an error - Purpose: Missing files are unreadable
        self.files.borrow().get(location).cloned().ok_or_else(|| CheckerError::Unreadable(format!("cannot read {location}")))
    }
    // Define writing - Purpose: Record and store
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Tests check what was written
        self.calls.borrow_mut().push(format!("write {location}"));
        // Store the bytes - Purpose: Tests read them back
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Return success - Purpose: Memory cannot fail
        Ok(())
    }
}

// Define a function called run with files and arguments - Purpose: One line per test case
#[allow(dead_code)]
// Define a function called run - Purpose: Arrange storage and execute one command
pub fn run(files: &[(&str, &str)], arguments: &[&str]) -> (Execution, MemoryStorage) {
    // Create the fake - Purpose: Empty storage
    let storage = MemoryStorage::default();
    // Loop block: store each file - Purpose: Arrange the test
    for (name, text) in files {
        // Insert the file - Purpose: Make it readable
        storage.files.borrow_mut().insert(name.to_string(), text.as_bytes().to_vec());
    }
    // Turn arguments into owned text - Purpose: Match the entry point
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Run the command - Purpose: Act
    let execution = command_line_run(&storage, &owned);
    // Return both - Purpose: Assert on output and calls
    (execution, storage)
}

// Define a function called status with a report and a rule - Purpose: Read one rule result
#[allow(dead_code)]
// Define a function called status - Purpose: Read one rule from the report
pub fn status(execution: &Execution, rule: &str) -> String {
    // Parse the report - Purpose: It must be JSON
    let report: serde_json::Value = serde_json::from_str(&execution.output).unwrap_or_else(|_| panic!("no report: {}", execution.error));
    // Find the rule - Purpose: Return its status or absent
    report["results"].as_array().unwrap().iter().find(|item| item["rule"] == rule).map(|item| item["status"].as_str().unwrap().to_string()).unwrap_or_else(|| "absent".to_string())
}
