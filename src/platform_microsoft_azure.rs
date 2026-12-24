// Import the error helper - Purpose: Report setup failures
use crate::error_model::{error_model_unreadable, Outcome};
// Import the Azure builder - Purpose: The only place the Azure client is named
use object_store::azure::MicrosoftAzureBuilder;
// Import the store trait - Purpose: One common type
use object_store::ObjectStore;
// Import Arc - Purpose: Share the store
use std::sync::Arc;

// Define a function called platform_microsoft_azure_open_store_from_builder - Purpose: Finish a store from any builder so tests can point at an emulator
pub fn platform_microsoft_azure_open_store_from_builder(builder: MicrosoftAzureBuilder, container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Name the container - Purpose: Required
    let mut named = builder.with_container_name(container);
    // Name the account when the address did - Purpose: Otherwise the standard variable is used
    if !account.is_empty() {
        // Set it - Purpose: From the address
        named = named.with_account(account);
    }
    // Build the store - Purpose: The platform's error text is not copied
    let store = named.build().map_err(|_| error_model_unreadable("the Azure store could not be set up; check the account and credentials"))?;
    // Return the store - Purpose: Hand it over
    Ok(Arc::new(store))
}

// Define a function called platform_microsoft_azure_open_store - Purpose: Open with the standard credential search
pub fn platform_microsoft_azure_open_store(container: &str, account: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Variables and attached identity
    platform_microsoft_azure_open_store_from_builder(MicrosoftAzureBuilder::from_env(), container, account)
}
