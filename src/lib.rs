// Declare the command line module - Purpose: Turn arguments into settings and results into exit codes
pub mod command_line;
// Declare the error model module - Purpose: Name the error kinds and their exit codes
pub mod error_model;
// Declare the location module - Purpose: Parse local and cloud addresses
pub mod location;
// Declare the matching module - Purpose: Compare rules with text units
pub mod matching;
// Declare the notebook reader module - Purpose: Read notebook code cells
pub mod notebook_reader;
// Declare the pipeline reader module - Purpose: Read pipeline YAML files
pub mod pipeline_reader;
// Declare the project module - Purpose: Discover files, apply limits and order the scan
pub mod project;
// Declare the python reader module - Purpose: Read Python source as data
pub mod python_reader;
// Declare the report module - Purpose: Group findings and decide the verdict
pub mod report;
// Declare the report writer module - Purpose: Render a report as text or JSON
pub mod report_writer;
// Declare the rule table module - Purpose: Load and check the rules
pub mod rule_table;
// Declare the storage adapter module - Purpose: List, read and write through one interface
pub mod storage_adapter;
// Declare the strict JSON module - Purpose: Refuse repeated keys and deep nesting
pub mod strict_json;
// Declare the structured query reader module - Purpose: Read SQL into statements and strings
pub mod structured_query_reader;
// Declare the text unit module - Purpose: The one shape every reader produces
pub mod text_unit;

// Build the next item only with cloud storage - Purpose: The default build contains no cloud code
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: Reach object stores through one adapter
pub mod cloud_storage;
// Build the next item only for Google - Purpose: Keep each platform behind its own switch
#[cfg(feature = "google_cloud")]
// Declare the Google platform module - Purpose: The only place the Google client is named
pub mod platform_google_cloud;
// Build the next item only for Amazon - Purpose: Keep each platform behind its own switch
#[cfg(feature = "amazon_web_services")]
// Declare the Amazon platform module - Purpose: The only place the Amazon client is named
pub mod platform_amazon_web_services;
// Build the next item only for Azure - Purpose: Keep each platform behind its own switch
#[cfg(feature = "microsoft_azure")]
// Declare the Azure platform module - Purpose: The only place the Azure client is named
pub mod platform_microsoft_azure;
