// Import the error helpers - Purpose: Every failure is unreadable input
use crate::error_model::{error_model_unreadable, Outcome, ScanError};
// Import the location parser - Purpose: Split addresses
use crate::location::{location_final_name, location_parse, LocationPlatform, ParsedLocation};
// Import the local adapter and interface - Purpose: Local paths behave the same
use crate::storage_adapter::{Entry, LocalStorage, StorageAdapter, STORAGE_FILE_COUNT_LIMIT, STORAGE_FOLDER_DEPTH_LIMIT};
// Import the stream helper - Purpose: Read listings and objects piece by piece
use futures::StreamExt;
// Import the object store pieces - Purpose: One interface for all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import Arc - Purpose: Share a store
use std::sync::Arc;

// Define the factory interface - Purpose: The seam where tests use an emulator or a memory store
pub trait CloudStoreFactory {
    // Open a store - Purpose: One per container
    fn open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the real factory - Purpose: Standard credential search of each platform
pub struct EnvironmentStoreFactory;

// Implement it - Purpose: Choose the platform file
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Open a store - Purpose: Delegate by platform, refusing missing features
    fn open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Choose by platform - Purpose: Each arm exists only with its feature
        match location.platform {
            // Build this arm with the Google feature - Purpose: Optional platform
            #[cfg(feature = "google_cloud")]
            // Google - Purpose: Delegate
            LocationPlatform::GoogleCloud => crate::platform_google_cloud::platform_google_cloud_open_store(&location.container),
            // Build this arm with the Amazon feature - Purpose: Optional platform
            #[cfg(feature = "amazon_web_services")]
            // Amazon - Purpose: Delegate
            LocationPlatform::AmazonWebServices => crate::platform_amazon_web_services::platform_amazon_web_services_open_store(&location.container),
            // Build this arm with the Azure feature - Purpose: Optional platform
            #[cfg(feature = "microsoft_azure")]
            // Azure - Purpose: Delegate
            LocationPlatform::MicrosoftAzure => crate::platform_microsoft_azure::platform_microsoft_azure_open_store(&location.container, &location.account),
            // Allow this arm to be unreachable - Purpose: With all features every platform has an arm
            #[allow(unreachable_patterns)]
            // A platform not built - Purpose: Say so
            _ => Err(error_model_unreadable("this cloud address needs a feature that is not built into this program")),
        }
    }
}

// Define the routing storage - Purpose: Local paths go local, addresses go to their store
pub struct CloudStorage {
    // The store factory - Purpose: Real or test
    factory: Box<dyn CloudStoreFactory>,
}

// Implement its helpers - Purpose: Opening and running
impl CloudStorage {
    // Define a constructor - Purpose: Take any factory
    pub fn new(factory: Box<dyn CloudStoreFactory>) -> Self {
        // Return it - Purpose: Ready
        CloudStorage { factory }
    }
    // Define a blocking runner - Purpose: The object store is asynchronous
    fn run<T>(&self, future: impl std::future::Future<Output = Outcome<T>>) -> Outcome<T> {
        // Build a small runtime with network and timers - Purpose: One operation at a time
        tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_unreadable("the network runtime could not start"))?.block_on(future)
    }
}

// Define a function called cloud_storage_fail - Purpose: A short safe message that names no credential
fn cloud_storage_fail(action: &str, address: &str) -> ScanError {
    // Return the error - Purpose: The platform's own text is not copied
    error_model_unreadable(&format!("the cloud store could not {action} {address}"))
}

// Define a function called cloud_storage_object_path - Purpose: Take a key exactly as the store lists it
fn cloud_storage_object_path(path: &str, address: &str) -> Outcome<ObjectPath> {
    // Parse without re-encoding - Purpose: A listed key must be readable again
    ObjectPath::parse(path).map_err(|_| cloud_storage_fail("use the object name in", address))
}

// Implement the interface - Purpose: Same behavior as local files
impl StorageAdapter for CloudStorage {
    // List objects under a prefix, or one object - Purpose: Both are allowed as the root
    fn list_files(&self, root: &str) -> Outcome<Vec<Entry>> {
        // Parse the root - Purpose: Choose local or cloud
        let location = location_parse(root)?;
        // Delegate a local path - Purpose: Unchanged behavior
        if location.platform == LocationPlatform::Local {
            // List locally - Purpose: Done
            return LocalStorage.list_files(root);
        }
        // Open the store - Purpose: For this container
        let store = self.factory.open_store(&location)?;
        // Find the address of the container - Purpose: Rebuild object addresses
        let trimmed = root.strip_suffix('/').unwrap_or(root);
        // Drop the path part - Purpose: Keys are relative to the container
        let base = trimmed.strip_suffix(location.path.as_str()).unwrap_or(trimmed).trim_end_matches('/').to_string();
        // Run the listing - Purpose: Asynchronous store
        self.run(async {
            // Make the prefix - Purpose: Empty means the whole container
            let prefix = (!location.path.is_empty()).then(|| ObjectPath::from(location.path.as_str()));
            // Start the listing - Purpose: A stream of objects
            let mut listing = store.list(prefix.as_ref());
            // Start the entries and a flag for any object - Purpose: Tell an empty prefix apart
            let (mut entries, mut found) = (Vec::new(), false);
            // Loop over objects - Purpose: Stop past the count limit
            while let Some(item) = listing.next().await {
                // Take the object or fail - Purpose: A partial listing must not pass
                let object = item.map_err(|_| cloud_storage_fail("list", root))?;
                // Remember that something exists - Purpose: The root is real
                found = true;
                // Take the key - Purpose: The full object name
                let key = object.location.as_ref();
                // Compute the relative path - Purpose: As local files do
                let relative = key.strip_prefix(location.path.as_str()).unwrap_or(key).trim_start_matches('/').to_string();
                // Keep files a reader understands - Purpose: Others are not inputs
                if crate::project::project_is_scanned_name(&relative) {
                    // Name a deep path instead of reading it - Purpose: The same limit as local folders
                    let problem = (relative.matches('/').count() > STORAGE_FOLDER_DEPTH_LIMIT).then(|| "the folder is deeper than 32 levels".to_string());
                    // Keep the entry - Purpose: With its full address
                    entries.push(Entry { relative, address: format!("{base}/{key}"), problem });
                }
                // Stop past the limit - Purpose: Guard memory
                if entries.len() > STORAGE_FILE_COUNT_LIMIT {
                    // Leave the loop - Purpose: The project module names the refusal
                    break;
                }
            }
            // Try the root as one object - Purpose: A single file may be named
            if !found {
                // Require a path - Purpose: An empty or missing container is unreadable
                let single = prefix.ok_or_else(|| cloud_storage_fail("find anything under", root))?;
                // Ask for its details - Purpose: Existence check
                store.head(&single).await.map_err(|_| cloud_storage_fail("find anything under", root))?;
                // Return one entry - Purpose: Named by its final name
                entries.push(Entry { relative: location_final_name(root), address: root.to_string(), problem: None });
            }
            // Return the entries - Purpose: Finished
            Ok(entries)
        })
    }
    // Read a bounded object - Purpose: Stop as soon as it is too large
    fn read_bytes(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Parse the address - Purpose: Choose local or cloud
        let location = location_parse(address)?;
        // Delegate a local path - Purpose: Unchanged behavior
        if location.platform == LocationPlatform::Local {
            // Read locally - Purpose: Done
            return LocalStorage.read_bytes(address, limit);
        }
        // Open the store - Purpose: For this container
        let store = self.factory.open_store(&location)?;
        // Run the read - Purpose: Asynchronous store
        self.run(async {
            // Ask for the object - Purpose: As a stream
            let mut stream = store.get(&cloud_storage_object_path(&location.path, address)?).await.map_err(|_| cloud_storage_fail("read", address))?.into_stream();
            // Start the buffer - Purpose: Collect
            let mut bytes = Vec::new();
            // Loop over pieces - Purpose: Check the size as they arrive
            while let Some(piece) = stream.next().await {
                // Add the piece - Purpose: Grow the buffer
                bytes.extend_from_slice(&piece.map_err(|_| cloud_storage_fail("read", address))?);
                // Stop when too large - Purpose: The caller sees the oversize
                if bytes.len() as u64 > limit {
                    // Leave the loop - Purpose: Enough is known
                    break;
                }
            }
            // Return the bytes - Purpose: Finished
            Ok(bytes)
        })
    }
    // Write a report object - Purpose: Save to any platform
    fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the address - Purpose: Choose local or cloud
        let location = location_parse(address)?;
        // Delegate a local path - Purpose: Unchanged behavior
        if location.platform == LocationPlatform::Local {
            // Write locally - Purpose: Done
            return LocalStorage.write_bytes(address, bytes);
        }
        // Open the store - Purpose: For this container
        let store = self.factory.open_store(&location)?;
        // Run the write - Purpose: Asynchronous store
        self.run(async { store.put(&cloud_storage_object_path(&location.path, address)?, bytes.to_vec().into()).await.map(|_| ()).map_err(|_| cloud_storage_fail("write", address)) })
    }
}
