// Import the error helper - Purpose: Report setup failures
use crate::error_model::{error_model_unreadable, Outcome};
// Import the Amazon builder - Purpose: The only place the Amazon client is named
use object_store::aws::AmazonS3Builder;
// Import the store trait - Purpose: One common type
use object_store::ObjectStore;
// Import Arc - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_amazon_web_services_open_store_from_builder - Purpose: Finish a store from any builder so tests can point at an emulator
pub fn platform_amazon_web_services_open_store_from_builder(builder: AmazonS3Builder, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: The platform's error text could name a credential, so it is not copied
    let store = builder.with_bucket_name(bucket).build().map_err(|_| error_model_unreadable("the Amazon store could not be set up; check the standard credentials and region"))?;
    // Return the store - Purpose: Hand it over
    Ok(Arc::new(store))
}

// Define a function called platform_amazon_web_services_open_store - Purpose: Open with the standard credential search
pub fn platform_amazon_web_services_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables, files and attached identity
    platform_amazon_web_services_open_store_from_builder(AmazonS3Builder::from_env(), bucket)
}
