// Import the error helper - Purpose: Report setup failures
use crate::error_model::{error_model_unreadable, Outcome};
// Import the Google builder - Purpose: The only place the Google client is named
use object_store::gcp::GoogleCloudStorageBuilder;
// Import the store trait - Purpose: One common type
use object_store::ObjectStore;
// Import Arc - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_google_cloud_open_store_from_builder - Purpose: Finish a store from any builder so tests can point at an emulator
pub fn platform_google_cloud_open_store_from_builder(builder: GoogleCloudStorageBuilder, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: The platform's error text could name a credential, so it is not copied
    let store = builder.with_bucket_name(bucket).build().map_err(|_| error_model_unreadable("the Google Cloud store could not be set up; check the standard credentials and settings"))?;
    // Return the store - Purpose: Hand it over
    Ok(Arc::new(store))
}

// Define a function called platform_google_cloud_apply_emulator - Purpose: Point at a local look-alike without credentials
pub fn platform_google_cloud_apply_emulator(builder: GoogleCloudStorageBuilder, host: &str) -> GoogleCloudStorageBuilder {
    // Add the plain web scheme when missing - Purpose: A bare host and port is allowed
    let base = if host.contains("://") { host.to_string() } else { format!("http://{host}") };
    // Build a placeholder credential - Purpose: The write path asks for one; this text is not a secret
    let placeholder: object_store::gcp::GcpCredentialProvider = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Apply the settings - Purpose: No real credential is searched for or sent
    builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder)
}

// Define a function called platform_google_cloud_open_store - Purpose: Open with the standard credential search
pub fn platform_google_cloud_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables, files and attached identity
    let builder = GoogleCloudStorageBuilder::from_env();
    // Read the standard emulator variable - Purpose: Local testing only
    let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Use the emulator when named - Purpose: Otherwise the real service
    let chosen = if emulator.trim().is_empty() { builder } else { platform_google_cloud_apply_emulator(builder, emulator.trim()) };
    // Finish the store - Purpose: Same error handling
    platform_google_cloud_open_store_from_builder(chosen, bucket)
}
