// Import the error types - Purpose: Report unreadable locations
use crate::error_model::{CheckerError, Outcome};
// Import the Read trait - Purpose: Read no more bytes than the limit allows
use std::io::Read;

// Define the trait called StorageAdapter - Purpose: The only door through which the core touches stored files
pub trait StorageAdapter {
    // Declare reading with a byte limit - Purpose: A huge file is refused before it fills memory
    fn storage_adapter_read(&self, location: &str, maximum_bytes: usize) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store a report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the structure called LocalStorage - Purpose: The open source implementation on the local filesystem
pub struct LocalStorage;

// Define a function called storage_adapter_is_cloud with a location - Purpose: Recognize the three cloud address forms
pub fn storage_adapter_is_cloud(location: &str) -> bool {
    // Test each prefix - Purpose: Everything else is a local path
    ["gs://", "s3://", "abfss://"].iter().any(|prefix| location.starts_with(prefix))
}

// Define a function called storage_adapter_require_local with a location - Purpose: The default build has no cloud part
fn storage_adapter_require_local(location: &str) -> Outcome<()> {
    // Conditional block: refuse cloud addresses - Purpose: Say how to get support instead of guessing
    if storage_adapter_is_cloud(location) {
        // Return the refusal - Purpose: Exit code three
        return Err(CheckerError::Unreadable(format!("the location {location} needs a program built with the feature cloud_storage")));
    }
    // Return success - Purpose: The path is local
    Ok(())
}

// Implement the adapter for the local filesystem - Purpose: Make local files readable
impl StorageAdapter for LocalStorage {
    // Define reading - Purpose: Read at most one byte past the limit
    fn storage_adapter_read(&self, location: &str, maximum_bytes: usize) -> Outcome<Vec<u8>> {
        // Require a local path - Purpose: No cloud part here
        storage_adapter_require_local(location)?;
        // Build the message for failures - Purpose: Name the file
        let fail = |error: std::io::Error| CheckerError::Unreadable(format!("cannot read {location}: {error}"));
        // Read the file information - Purpose: Refuse devices and pipes that never end
        let metadata = std::fs::metadata(location).map_err(fail)?;
        // Conditional block: only plain files are read - Purpose: A pipe would block for ever
        if !metadata.is_file() {
            // Return the refusal - Purpose: Exit code three
            return Err(CheckerError::Unreadable(format!("cannot read {location}: it is not a plain file")));
        }
        // Create the buffer - Purpose: Hold the bytes
        let mut bytes = Vec::new();
        // Read up to one byte past the limit - Purpose: Detect an oversized file cheaply
        std::fs::File::open(location).map_err(fail)?.take(maximum_bytes as u64 + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Conditional block: refuse oversized files - Purpose: Enforce the input limit
        if bytes.len() > maximum_bytes {
            // Return the refusal - Purpose: Exit code three
            return Err(CheckerError::Unreadable(format!("{location} is larger than {maximum_bytes} bytes")));
        }
        // Return the bytes - Purpose: Hand them to the caller
        Ok(bytes)
    }

    // Define writing - Purpose: Write a whole file
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Require a local path - Purpose: No cloud part here
        storage_adapter_require_local(location)?;
        // Write the bytes - Purpose: Map failures to exit code three
        std::fs::write(location, bytes).map_err(|error| CheckerError::Unreadable(format!("cannot write {location}: {error}")))
    }
}
