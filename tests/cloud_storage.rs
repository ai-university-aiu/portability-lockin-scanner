// Build these tests only with cloud storage - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Include the shared helpers - Purpose: One way to run commands
mod common;
// Import the helpers - Purpose: Run and find inputs
use common::{common_inputs, common_run};
// Import the adapter and factory seam - Purpose: The part under test
use portability_lockin_scanner::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the outcome type - Purpose: The factory returns it
use portability_lockin_scanner::error_model::Outcome;
// Import the location types - Purpose: Record which platform was asked for
use portability_lockin_scanner::location::{LocationPlatform, ParsedLocation};
// Import the local adapter and interface - Purpose: Compare answers
use portability_lockin_scanner::storage_adapter::{LocalStorage, StorageAdapter};
// Import the in-memory store - Purpose: A stand-in for all three platforms
use object_store::{memory::InMemory, ObjectStore};
// Import Arc and Mutex - Purpose: Share the store and record calls
use std::sync::{Arc, Mutex};

// Define the mock factory - Purpose: One shared memory store
struct MemoryFactory {
    // The store - Purpose: Shared between calls
    store: Arc<InMemory>,
    // The platforms asked for - Purpose: Check routing
    asked: Arc<Mutex<Vec<LocationPlatform>>>,
}

// Implement the factory - Purpose: Hand out the memory store
impl CloudStoreFactory for MemoryFactory {
    // Open a store - Purpose: Record and return
    fn open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Record the platform - Purpose: Routing check
        self.asked.lock().unwrap().push(location.platform);
        // Return the store - Purpose: Same for every platform
        Ok(self.store.clone())
    }
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check every address form against the local answer - Purpose: Same bytes on every platform
fn test_storage_adapter_reads_through_each_platform() {
    // Find the local project - Purpose: The reference
    let local = format!("{}/example_project", common_inputs());
    // Loop over the schemes - Purpose: All three platforms
    for (prefix, platform) in [("gs://bucket", LocationPlatform::GoogleCloud), ("s3://bucket", LocationPlatform::AmazonWebServices), ("abfss://files@account.dfs.core.windows.net", LocationPlatform::MicrosoftAzure)] {
        // Build the adapter over a fresh memory store - Purpose: Isolated
        let asked = Arc::new(Mutex::new(Vec::new()));
        // Make the adapter - Purpose: With the mock factory
        let storage = CloudStorage::new(Box::new(MemoryFactory { store: Arc::new(InMemory::new()), asked: asked.clone() }));
        // Copy the project into the store - Purpose: Through the adapter's write
        LocalStorage.list_files(&local).unwrap().iter().for_each(|entry| storage.write_bytes(&format!("{prefix}/example_project/{}", entry.relative), &std::fs::read(&entry.address).unwrap()).unwrap());
        // Copy the rules too - Purpose: Rules may live in the cloud
        storage.write_bytes(&format!("{prefix}/rules.json"), include_bytes!("../rules/rules.json")).unwrap();
        // Scan the cloud folder - Purpose: JSON answer
        let cloud = common_run(&storage, &["scan", "--path", &format!("{prefix}/example_project"), "--rules", &format!("{prefix}/rules.json"), "--output_format", "json"]);
        // Scan the local folder - Purpose: Reference
        let reference = common_run(&LocalStorage, &["scan", "--path", &local, "--rules", &format!("{}/rules.json", common_inputs()), "--output_format", "json"]);
        // Compare bytes and codes - Purpose: Identical
        assert_eq!((cloud.0, cloud.1), (reference.0, reference.1), "{prefix}");
        // Scan a single object - Purpose: A file may be named
        assert_eq!(common_run(&storage, &["scan", "--path", &format!("{prefix}/example_project/train.sql"), "--rules", &format!("{prefix}/rules.json")]).0, 1);
        // A missing folder is unreadable - Purpose: Never an empty pass
        assert_eq!(common_run(&storage, &["scan", "--path", &format!("{prefix}/nothing"), "--rules", &format!("{prefix}/rules.json")]).0, 3);
        // Check routing - Purpose: Only the matching platform was opened
        assert!(asked.lock().unwrap().iter().all(|found| *found == platform));
    }
}
