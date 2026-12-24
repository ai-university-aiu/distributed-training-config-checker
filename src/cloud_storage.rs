//! Object storage on Google Cloud, Amazon Web Services and Microsoft Azure through the open source object_store library.
// Import the error types - Purpose: Report unreadable locations
use crate::error_model::{CheckerError, Outcome};
// Import the door and the local adapter - Purpose: Local paths keep working
use crate::storage_adapter::{storage_adapter_is_cloud, LocalStorage, StorageAdapter};
// Import stream reading - Purpose: Stop at the byte limit
use futures::StreamExt;
// Import the three builders - Purpose: One per cloud
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::{GcpCredential, GoogleCloudStorageBuilder}, path::Path as ObjectPath, ObjectStore, ObjectStoreExt, StaticCredentialProvider};
// Import shared ownership - Purpose: Stores are shared handles
use std::sync::Arc;

// Define the structure called CloudStorage - Purpose: The adapter that reaches cloud and local locations
pub struct CloudStorage;

// Define a function called cloud_storage_open with a location - Purpose: Build the store and object path of one address
fn cloud_storage_open(location: &str) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
    // Build the error - Purpose: Exit code three
    let fail = |what: &str| CheckerError::Unreadable(format!("the location {location} {what}"));
    // Split the scheme - Purpose: Choose the cloud
    let (scheme, rest) = location.split_once("://").ok_or_else(|| fail("is not a cloud address"))?;
    // Split container and object - Purpose: Both are needed
    let (authority, path) = rest.split_once('/').ok_or_else(|| fail("names no object"))?;
    // Conditional block: empty parts - Purpose: Refuse before any network use
    if authority.is_empty() || path.is_empty() {
        // Return the refusal - Purpose: Exit code three
        return Err(fail("needs a container and an object"));
    }
    // Parse the object path - Purpose: Library rules
    let path = ObjectPath::parse(path).map_err(|_| fail("has a path the store cannot accept"))?;
    // Hide library detail - Purpose: It may name credentials
    let setup = |_| fail("could not be set up; check the standard credential and region settings");
    // Match the scheme - Purpose: One builder each
    let store: Arc<dyn ObjectStore> = match scheme {
        // Build the Amazon store - Purpose: Standard settings
        "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(authority).build().map_err(setup)?),
        // The Google arm - Purpose: Build the Google store
        "gs" => {
            // Start from standard settings - Purpose: Real credentials by default
            let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(authority);
            // Read the emulator address - Purpose: Testing only
            let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
            // Conditional block: an emulator is named - Purpose: Send no real credential to it
            if !emulator.trim().is_empty() {
                // Complete the address - Purpose: Plain http locally
                let base = if emulator.contains("://") { emulator.trim().to_string() } else { format!("http://{}", emulator.trim()) };
                // Make a placeholder - Purpose: Not a secret
                let placeholder = GcpCredential { bearer: "local-emulator-placeholder".to_string() };
                // Point at the emulator - Purpose: No credential search
                builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(Arc::new(StaticCredentialProvider::new(placeholder)));
            }
            // Return the Google store - Purpose: Built
            Arc::new(builder.build().map_err(setup)?)
        }
        // The Azure arm - Purpose: Build the Azure store
        "abfss" => {
            // Split container and account - Purpose: Azure form
            let (container, host) = authority.split_once('@').filter(|(container, host)| !container.is_empty() && !host.is_empty()).ok_or_else(|| fail("must have the form abfss://container@account.dfs.core.windows.net/object"))?;
            // Take the account name - Purpose: First label of the host
            let account = host.split('.').next().unwrap_or(host);
            // Return the Azure store - Purpose: Built
            Arc::new(MicrosoftAzureBuilder::from_env().with_container_name(container).with_account(account).build().map_err(setup)?)
        }
        // Refuse others - Purpose: Three clouds only
        _ => return Err(fail("uses an unknown scheme")),
    };
    // Return both - Purpose: Ready
    Ok((store, path))
}

// Define a function called cloud_storage_reason with an error - Purpose: Describe a failure without leaking detail
fn cloud_storage_reason(error: object_store::Error) -> &'static str {
    // Match the kind - Purpose: Three plain reasons
    match error {
        // Missing object - Purpose: Plain words
        object_store::Error::NotFound { .. } => "the object was not found",
        // Access problem - Purpose: Plain words
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing",
        // Anything else - Purpose: Plain words
        _ => "the store could not be reached or refused the request",
    }
}

// Define a function called cloud_storage_runtime - Purpose: A small runtime to drive the asynchronous library
fn cloud_storage_runtime() -> Outcome<tokio::runtime::Runtime> {
    // Return the runtime - Purpose: Internal error otherwise
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| CheckerError::Internal("the runtime for cloud storage could not start".into()))
}

// Implement the adapter - Purpose: Local paths go to the local adapter and cloud addresses to the cloud
impl StorageAdapter for CloudStorage {
    // Define reading - Purpose: Stream the object and stop past the limit
    fn storage_adapter_read(&self, location: &str, maximum_bytes: usize) -> Outcome<Vec<u8>> {
        // Conditional block: a local path - Purpose: Same behavior as the default build
        if !storage_adapter_is_cloud(location) {
            // Delegate - Purpose: Local read
            return LocalStorage.storage_adapter_read(location, maximum_bytes);
        }
        // Open the store - Purpose: Validates the address
        let (store, path) = cloud_storage_open(location)?;
        // Build the error - Purpose: Exit code three
        let fail = |error| CheckerError::Unreadable(format!("cannot read {location}: {}", cloud_storage_reason(error)));
        // Run the download - Purpose: Collect pieces while counting
        cloud_storage_runtime()?.block_on(async {
            // Start the download - Purpose: Piece by piece
            let mut stream = store.get(&path).await.map_err(fail)?.into_stream();
            // Create the buffer - Purpose: Hold the object
            let mut bytes = Vec::new();
            // Loop block: each piece - Purpose: Enforce the limit early
            while let Some(piece) = stream.next().await {
                // Add the piece - Purpose: Grow the buffer
                bytes.extend_from_slice(&piece.map_err(fail)?);
                // Conditional block: too large - Purpose: Stop downloading
                if bytes.len() > maximum_bytes {
                    // Return the refusal - Purpose: Exit code three
                    return Err(CheckerError::Unreadable(format!("{location} is larger than {maximum_bytes} bytes")));
                }
            }
            // Return the bytes - Purpose: Done
            Ok(bytes)
        })
    }

    // Define writing - Purpose: Put the whole object
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: a local path - Purpose: Same behavior as the default build
        if !storage_adapter_is_cloud(location) {
            // Delegate - Purpose: Local write
            return LocalStorage.storage_adapter_write(location, bytes);
        }
        // Open the store - Purpose: Validates the address
        let (store, path) = cloud_storage_open(location)?;
        // Upload - Purpose: Map failures to exit code three
        cloud_storage_runtime()?.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| CheckerError::Unreadable(format!("cannot write {location}: {}", cloud_storage_reason(error))))
    }
}
