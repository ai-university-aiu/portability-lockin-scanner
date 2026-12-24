// Import the error helpers - Purpose: Report bad addresses
use crate::error_model::{error_model_unreadable, Outcome};

// Derive common behaviors - Purpose: Platforms are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define where a location lives - Purpose: Choose the adapter
pub enum LocationPlatform {
    // A local path - Purpose: No network
    Local,
    // A gs address - Purpose: Google
    GoogleCloud,
    // An s3 address - Purpose: Amazon
    AmazonWebServices,
    // An abfss address - Purpose: Azure
    MicrosoftAzure,
}

// Derive common behaviors - Purpose: Locations are compared in tests
#[derive(Debug, Clone, PartialEq, Eq)]
// Define a parsed location - Purpose: The parts an adapter needs
pub struct ParsedLocation {
    // The platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // The bucket or container - Purpose: Which store
    pub container: String,
    // The Azure account, or empty - Purpose: Which account
    pub account: String,
    // The path inside - Purpose: Which object or folder
    pub path: String,
}

// Define a function called location_parse - Purpose: Split an address into its parts
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Find the scheme - Purpose: Anything without one is local
    let Some((scheme, rest)) = text.split_once("://") else {
        // Return the local path - Purpose: Keep it unchanged
        return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: text.to_string() });
    };
    // Choose the platform - Purpose: Only three schemes are known
    let platform = match scheme {
        // Google - Purpose: Map it
        "gs" => LocationPlatform::GoogleCloud,
        // Amazon - Purpose: Map it
        "s3" => LocationPlatform::AmazonWebServices,
        // Azure - Purpose: Map it
        "abfss" => LocationPlatform::MicrosoftAzure,
        // Other - Purpose: Refuse
        _ => return Err(error_model_unreadable("the address scheme must be gs, s3 or abfss")),
    };
    // Split the container from the path - Purpose: The first slash divides them
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split an Azure account from the container - Purpose: The long form names both
    let (container, account) = match authority.split_once('@') {
        // Long form - Purpose: The account is the first host label
        Some((container, host)) if platform == LocationPlatform::MicrosoftAzure => (container, host.split('.').next().unwrap_or("")),
        // An at sign elsewhere - Purpose: Never accept credentials in an address
        Some(_) => return Err(error_model_unreadable("an address must not hold user information")),
        // Short form - Purpose: No account named
        None => (authority, ""),
    };
    // Drop a trailing slash - Purpose: A folder may be written either way
    let path = path.strip_suffix('/').unwrap_or(path);
    // Refuse empty names and dot segments - Purpose: No ambiguous or escaping paths
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|segment| matches!(segment, "" | "." | ".."))) {
        // Return the refusal - Purpose: Say what is wrong
        return Err(error_model_unreadable("the address needs a container name and a path without empty or dot segments"));
    }
    // Return the parts - Purpose: Ready for an adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}

// Define a function called location_final_name - Purpose: The last segment, which is the same on every platform
pub fn location_final_name(text: &str) -> String {
    // Drop trailing slashes and take the last piece - Purpose: Reports must not differ by platform
    text.trim_end_matches('/').rsplit('/').next().unwrap_or(".").to_string()
}
