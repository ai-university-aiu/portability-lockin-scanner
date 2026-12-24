// Include the shared helpers - Purpose: One way to run commands
mod common;
// Import the helpers - Purpose: Run and find inputs
use common::{common_inputs, common_run};
// Import the local storage - Purpose: Real files
use portability_lockin_scanner::storage_adapter::LocalStorage;
// Import the location parser - Purpose: Address forms
use portability_lockin_scanner::location::{location_parse, LocationPlatform};
// Import the JSON value - Purpose: Schema checks
use serde_json::Value;

// Define a helper that checks a document against a schema - Purpose: Published shapes must be true
fn valid(schema: &str, document: &str) -> bool {
    // Parse both - Purpose: Real validator
    let (schema, document): (Value, Value) = (serde_json::from_str(schema).unwrap(), serde_json::from_str(document).unwrap());
    // Validate - Purpose: True or false
    jsonschema::is_valid(&schema, &document)
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check reports and errors against schemas - Purpose: Every example project
fn test_reports_and_errors_match_their_schemas() {
    // Loop over the projects - Purpose: All five
    for project in ["example_project", "neutral_project", "broken_project", "comment_project", "move_project"] {
        // Scan as JSON with a target - Purpose: Exercise every field
        let output = common_run(&LocalStorage, &["scan", "--path", &format!("{}/{project}", common_inputs()), "--rules", &format!("{}/rules.json", common_inputs()), "--output_format", "json", "--target_platform", "azure"]).1;
        // Check - Purpose: Valid
        assert!(valid(include_str!("../schemas/report.schema.json"), &output), "{project}");
    }
    // Make an error - Purpose: A missing folder
    let (code, _, errors) = common_run(&LocalStorage, &["scan", "--path", "/no/such/folder", "--rules", &format!("{}/rules.json", common_inputs())]);
    // Check - Purpose: Code three and a valid response
    assert!(code == 3 && valid(include_str!("../schemas/error_response.schema.json"), errors.trim()));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the rule table schema - Purpose: It agrees with the program
fn test_rule_table_schema_agrees_with_the_program() {
    // Accept the shipped table and refuse the bad one - Purpose: Same verdicts
    assert!(valid(include_str!("../schemas/rule_table.schema.json"), include_str!("../rules/rules.json")));
    // Refuse the bad one - Purpose: Same verdict
    assert!(!valid(include_str!("../schemas/rule_table.schema.json"), include_str!("../conformance/inputs/invalid_tables/invalid_rules.json")));
    // The conformance copy is the shipped table - Purpose: No drift
    assert_eq!(include_str!("../conformance/inputs/rules.json"), include_str!("../rules/rules.json"));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check address forms - Purpose: All three schemes and refusals
fn test_location_forms() {
    // Parse the long Azure form - Purpose: Account and container
    let azure = location_parse("abfss://files@account.dfs.core.windows.net/a/b/").unwrap();
    // Check the parts - Purpose: Trailing slash dropped
    assert_eq!((azure.platform, azure.container.as_str(), azure.account.as_str(), azure.path.as_str()), (LocationPlatform::MicrosoftAzure, "files", "account", "a/b"));
    // Check the others - Purpose: Google, Amazon and local
    assert!(location_parse("gs://b").unwrap().platform == LocationPlatform::GoogleCloud && location_parse("s3://b/x").unwrap().platform == LocationPlatform::AmazonWebServices && location_parse("./x").unwrap().platform == LocationPlatform::Local);
    // Refuse bad forms - Purpose: Unknown scheme, no container, dot segments, credentials
    assert!(["ftp://x", "gs://", "s3://b/../x", "s3://user@b/x"].iter().all(|text| location_parse(text).is_err()));
}
