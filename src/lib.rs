//! Compares the files of a distributed training job without running any of them.
// Expose the error kinds - Purpose: Callers map exit codes
pub mod error_model;
// Expose the storage door - Purpose: Callers may supply their own
pub mod storage_adapter;
// Build only with the feature - Purpose: Keep the default build local
#[cfg(feature = "cloud_storage")]
// Expose the cloud adapter - Purpose: Object storage on three clouds
pub mod cloud_storage;
// Expose strict parsing - Purpose: JSON and YAML with limits
pub mod document;
// Expose the fact types - Purpose: The common language of readers and rules
pub mod facts;
// Expose the input readers - Purpose: One per format
pub mod readers;
// Expose the code scanner - Purpose: Read training code as text
pub mod code_reader;
// Expose the formula evaluator - Purpose: Team declared world size
pub mod formula;
// Expose the policy file - Purpose: Team settings
pub mod policy;
// Expose the rules - Purpose: The checks themselves
pub mod rules;
// Expose the report - Purpose: Output forms
pub mod report;
// Expose the command line - Purpose: Commands and exit codes
pub mod command_line;

// Re-export the entry point - Purpose: Short path for callers
pub use command_line::{command_line_run, Execution};

// Define a function called default_storage - Purpose: Give the storage the build supports
pub fn default_storage() -> Box<dyn storage_adapter::StorageAdapter> {
    // Choose the cloud adapter when built - Purpose: Reach cloud addresses
    #[cfg(feature = "cloud_storage")]
    // Return the cloud adapter - Purpose: It also reads local paths
    return Box::new(cloud_storage::CloudStorage);
    // Otherwise choose local - Purpose: The open source baseline
    #[cfg(not(feature = "cloud_storage"))]
    // Return the local adapter - Purpose: No cloud code in the build
    Box::new(storage_adapter::LocalStorage)
}
