// Import the error helpers - Purpose: Report invalid tables
use crate::error_model::{error_model_configuration, Outcome};
// Import the strict reader - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import the serializer - Purpose: Platforms and severities are written into reports
use serde::Serialize;
// Import the JSON value - Purpose: Check the table member by member
use serde_json::{Map, Value};
// Import the ordered set - Purpose: Find repeated identifiers
use std::collections::BTreeSet;

// Set the largest number of rules - Purpose: Bound the matching work
const RULE_TABLE_RULE_LIMIT: usize = 10_000;

// Derive common behaviors - Purpose: Platforms are compared and sorted
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
// Write names in snake case - Purpose: Match the published words
#[serde(rename_all = "snake_case")]
// Define the platforms - Purpose: Vendors that own constructs, plus the user's own machines
pub enum Platform {
    // Amazon - Purpose: One vendor
    AmazonWebServices,
    // Google - Purpose: One vendor
    GoogleCloud,
    // Microsoft - Purpose: One vendor
    MicrosoftAzure,
    // The user's own machines - Purpose: A move target only
    OpenSource,
}

// Derive common behaviors - Purpose: Severities are compared and written
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
// Write names in lowercase - Purpose: Match the published words
#[serde(rename_all = "lowercase")]
// Define the severities - Purpose: Only a blocker fails the gate
pub enum Severity {
    // Cannot run elsewhere without a rewrite - Purpose: Fails the gate
    Blocker,
    // Needs attention - Purpose: Printed only
    Warning,
    // For information - Purpose: Printed only
    Note,
}

// Derive common behaviors - Purpose: Kinds are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the pattern kinds - Purpose: Each says what a pattern is compared with
pub enum PatternKind {
    // Words in order within a statement - Purpose: SQL clauses
    SqlTokenSequence,
    // A called SQL function - Purpose: Vendor functions
    SqlFunctionName,
    // The end of a YAML key path - Purpose: Pipeline settings
    YamlKeyPath,
    // The start of a string or of a word in it - Purpose: Storage addresses
    StringPrefix,
    // Text anywhere in a string - Purpose: Image names
    StringContains,
    // A Python import - Purpose: Vendor libraries
    PythonImport,
    // A Python call - Purpose: Vendor functions
    PythonCallName,
    // A notebook magic - Purpose: Vendor shortcuts
    NotebookMagic,
}

// Derive common behaviors - Purpose: Rules are copied in tests
#[derive(Debug, Clone)]
// Define one rule - Purpose: One vendor-only construct
pub struct Rule {
    // The unique name - Purpose: Every hit cites it
    pub rule_identifier: String,
    // The owning vendor - Purpose: Group the hits
    pub platform: Platform,
    // What the pattern is compared with - Purpose: Choose the comparison
    pub pattern_kind: PatternKind,
    // The words or segments - Purpose: What to find
    pub pattern: Vec<String>,
    // The weight - Purpose: Decide the gate
    pub severity: Severity,
    // The plain sentence - Purpose: Say what leaving requires
    pub exit_cost_note: String,
    // Other platforms where it works - Purpose: Apply the move target
    pub also_supported_on: Vec<Platform>,
    // The supporting page - Purpose: Evidence for the rule
    pub evidence_address: Option<String>,
}

// Derive common behaviors - Purpose: Tables are copied in tests
#[derive(Debug, Clone)]
// Define the table - Purpose: The versioned list of rules
pub struct RuleTable {
    // The table version - Purpose: Printed in every output
    pub rule_table_version: String,
    // The table date - Purpose: Show staleness
    pub rule_table_date: String,
    // The rules - Purpose: The work list
    pub rules: Vec<Rule>,
}

// Define a function called rule_table_platform_from_name - Purpose: Turn a word into a platform
pub fn rule_table_platform_from_name(name: &str) -> Option<Platform> {
    // Choose by word - Purpose: Only the published words are known
    match name {
        // Amazon word - Purpose: Map it
        "amazon_web_services" => Some(Platform::AmazonWebServices),
        // Google word - Purpose: Map it
        "google_cloud" => Some(Platform::GoogleCloud),
        // Azure word and its short spelling - Purpose: The specification accepts both
        "microsoft_azure" | "azure" => Some(Platform::MicrosoftAzure),
        // Own machines - Purpose: Map it
        "open_source" => Some(Platform::OpenSource),
        // Anything else - Purpose: Unknown
        _ => None,
    }
}

// Define a function called rule_table_kind_from_name - Purpose: Turn a word into a pattern kind
fn rule_table_kind_from_name(name: &str) -> Option<PatternKind> {
    // Choose by word - Purpose: Only the published words are known
    match name {
        // Token sequence - Purpose: Map it
        "sql_token_sequence" => Some(PatternKind::SqlTokenSequence),
        // Function name - Purpose: Map it
        "sql_function_name" => Some(PatternKind::SqlFunctionName),
        // Key path - Purpose: Map it
        "yaml_key_path" => Some(PatternKind::YamlKeyPath),
        // Prefix - Purpose: Map it
        "string_prefix" => Some(PatternKind::StringPrefix),
        // Contains - Purpose: Map it
        "string_contains" => Some(PatternKind::StringContains),
        // Import - Purpose: Map it
        "python_import" => Some(PatternKind::PythonImport),
        // Call - Purpose: Map it
        "python_call_name" => Some(PatternKind::PythonCallName),
        // Magic - Purpose: Map it
        "notebook_magic" => Some(PatternKind::NotebookMagic),
        // Anything else - Purpose: Unknown
        _ => None,
    }
}

// Define a function called rule_table_is_whole_word_name - Purpose: Check the shape of an identifier
fn rule_table_is_whole_word_name(name: &str) -> bool {
    // Every part between underscores is lowercase letters or digits - Purpose: Enforce snake case
    name.split('_').all(|part| !part.is_empty() && part.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())) && name.starts_with(|letter: char| letter.is_ascii_lowercase())
}

// Define a function called rule_table_is_date - Purpose: Check the year-month-day shape
fn rule_table_is_date(text: &str) -> bool {
    // Compare every position with the shape - Purpose: No calendar library is needed
    text.len() == 10 && text.bytes().enumerate().all(|(position, byte)| if position == 4 || position == 7 { byte == b'-' } else { byte.is_ascii_digit() })
}

// Define a function called rule_table_text - Purpose: Read a required non-empty string member
fn rule_table_text(object: &Map<String, Value>, name: &str, place: &str, errors: &mut Vec<String>) -> String {
    // Read the member - Purpose: It must be a string with content
    match object.get(name).and_then(Value::as_str).filter(|text| !text.trim().is_empty()) {
        // Present - Purpose: Return it
        Some(text) => text.to_string(),
        // Absent or wrong - Purpose: Record the problem and continue
        None => {
            // Record it - Purpose: List every error
            errors.push(format!("{place}: the field {name} must be a non-empty string"));
            // Return empty - Purpose: Checking goes on
            String::new()
        }
    }
}

// Define a function called rule_table_refuse_unknown - Purpose: Catch misspelled field names
fn rule_table_refuse_unknown(object: &Map<String, Value>, known: &[&str], place: &str, errors: &mut Vec<String>) {
    // Loop over the unknown members - Purpose: Report each one
    for name in object.keys().filter(|name| !known.contains(&name.as_str())) {
        // Record it - Purpose: A typing mistake must not be ignored
        errors.push(format!("{place}: unknown field {name}"));
    }
}

// Define a function called rule_table_read_rule - Purpose: Check one rule and build it
fn rule_table_read_rule(value: &Value, place: &str, errors: &mut Vec<String>) -> Option<Rule> {
    // Require an object - Purpose: Nothing else can be a rule
    let Some(object) = value.as_object() else {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: a rule must be an object"));
        // Give up on this rule - Purpose: No members to read
        return None;
    };
    // Refuse unknown fields - Purpose: Catch typing mistakes
    rule_table_refuse_unknown(object, &["rule_identifier", "platform", "pattern_kind", "pattern", "severity", "exit_cost_note", "also_supported_on", "evidence_address", "checked_on"], place, errors);
    // Read the identifier - Purpose: Required
    let rule_identifier = rule_table_text(object, "rule_identifier", place, errors);
    // Check its shape - Purpose: Whole-word names only
    if !rule_identifier.is_empty() && !rule_table_is_whole_word_name(&rule_identifier) {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: rule_identifier must be lowercase snake_case"));
    }
    // Read the vendor - Purpose: A rule is owned by a cloud vendor, never by open source
    let platform = rule_table_platform_from_name(&rule_table_text(object, "platform", place, errors)).filter(|found| *found != Platform::OpenSource);
    // Read the kind - Purpose: Required
    let pattern_kind = rule_table_kind_from_name(&rule_table_text(object, "pattern_kind", place, errors));
    // Read the severity word - Purpose: Required
    let severity = match rule_table_text(object, "severity", place, errors).as_str() {
        // Blocker - Purpose: Map it
        "blocker" => Some(Severity::Blocker),
        // Warning - Purpose: Map it
        "warning" => Some(Severity::Warning),
        // Note - Purpose: Map it
        "note" => Some(Severity::Note),
        // Other - Purpose: Unknown
        _ => None,
    };
    // Read the pattern - Purpose: A list of non-empty strings
    let pattern: Vec<String> = object.get("pattern").and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).filter(|item| !item.is_empty()).map(str::to_string).collect()).unwrap_or_default();
    // Check the pattern is complete - Purpose: An empty or mixed list is a mistake
    if pattern.is_empty() || Some(pattern.len()) != object.get("pattern").and_then(Value::as_array).map(Vec::len) {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: pattern must be a non-empty list of non-empty strings"));
    }
    // Refuse a pattern of wildcards only - Purpose: It would match everything
    if !pattern.is_empty() && pattern.iter().all(|item| item == "any_segment") {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: pattern must name at least one real word"));
    }
    // Read the note - Purpose: Required
    let exit_cost_note = rule_table_text(object, "exit_cost_note", place, errors);
    // Read the other platforms - Purpose: Optional list
    let mut also_supported_on = Vec::new();
    // Check the optional list - Purpose: Every entry must be a known platform
    if let Some(listed) = object.get("also_supported_on") {
        // Read the entries - Purpose: Unknown words give nothing
        let found: Option<Vec<Platform>> = listed.as_array().and_then(|items| items.iter().map(|item| item.as_str().and_then(rule_table_platform_from_name)).collect());
        // Keep or report - Purpose: List every error
        match found {
            // Good list - Purpose: Keep it
            Some(platforms) => also_supported_on = platforms,
            // Bad list - Purpose: Record it
            None => errors.push(format!("{place}: also_supported_on must be a list of platform names")),
        }
    }
    // Read the evidence address - Purpose: Optional
    let evidence_address = object.get("evidence_address").map(|_| rule_table_text(object, "evidence_address", place, errors));
    // Check the address shape - Purpose: Evidence is a web page
    if evidence_address.as_deref().is_some_and(|address| !address.starts_with("https://")) {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: evidence_address must start with https://"));
    }
    // Check the reading date - Purpose: Evidence needs a date
    if (evidence_address.is_some() || object.contains_key("checked_on")) && !object.get("checked_on").and_then(Value::as_str).is_some_and(rule_table_is_date) {
        // Record it - Purpose: List every error
        errors.push(format!("{place}: checked_on must be a date written year-month-day"));
    }
    // Record unknown words - Purpose: Name each bad choice
    for (missing, name) in [(platform.is_none(), "platform"), (pattern_kind.is_none(), "pattern_kind"), (severity.is_none(), "severity")] {
        // Record when missing - Purpose: List every error
        if missing {
            // Record it - Purpose: Say which field
            errors.push(format!("{place}: unknown value for {name}"));
        }
    }
    // Build the rule when the choices are known - Purpose: Errors elsewhere still reject the table
    Some(Rule { rule_identifier, platform: platform?, pattern_kind: pattern_kind?, pattern, severity: severity?, exit_cost_note, also_supported_on, evidence_address })
}

// Define a function called rule_table_parse - Purpose: Check a whole table and list every error
pub fn rule_table_parse(bytes: &[u8]) -> Outcome<RuleTable> {
    // Read strict JSON - Purpose: Repeated keys and deep nesting are refused
    let document = strict_json_parse(bytes).map_err(|reason| error_model_configuration("the rule table is not acceptable JSON", vec![reason]))?;
    // Require an object - Purpose: The table has named members
    let object = document.as_object().ok_or_else(|| error_model_configuration("the rule table must be a JSON object", Vec::new()))?;
    // Start the error list - Purpose: Collect everything
    let mut errors = Vec::new();
    // Refuse unknown fields - Purpose: Catch typing mistakes
    rule_table_refuse_unknown(object, &["schema_version", "rule_table_version", "rule_table_date", "rules"], "table", &mut errors);
    // Check the schema version - Purpose: Only version one is understood
    if rule_table_text(object, "schema_version", "table", &mut errors) != "1" {
        // Record it - Purpose: List every error
        errors.push("table: schema_version must be \"1\"".to_string());
    }
    // Read the version - Purpose: Required
    let rule_table_version = rule_table_text(object, "rule_table_version", "table", &mut errors);
    // Read the date - Purpose: Required
    let rule_table_date = rule_table_text(object, "rule_table_date", "table", &mut errors);
    // Check the date shape - Purpose: Staleness must be readable
    if !rule_table_is_date(&rule_table_date) {
        // Record it - Purpose: List every error
        errors.push("table: rule_table_date must be a date written year-month-day".to_string());
    }
    // Read the rules - Purpose: At least one is needed
    let listed = object.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    // Check the count - Purpose: An empty table would pass everything
    if listed.is_empty() || listed.len() > RULE_TABLE_RULE_LIMIT {
        // Record it - Purpose: List every error
        errors.push("table: rules must be a list of between one and 10000 rules".to_string());
    }
    // Start the set of names - Purpose: Find repeats
    let mut seen = BTreeSet::new();
    // Start the rule list - Purpose: Collect good rules
    let mut rules = Vec::new();
    // Loop over the rules - Purpose: Check each one
    for (position, value) in listed.iter().take(RULE_TABLE_RULE_LIMIT).enumerate() {
        // Check one rule - Purpose: Errors are collected
        let Some(rule) = rule_table_read_rule(value, &format!("rule {}", position + 1), &mut errors) else { continue };
        // Check for a repeat - Purpose: Every hit must cite one rule
        if !seen.insert(rule.rule_identifier.clone()) {
            // Record it - Purpose: List every error
            errors.push(format!("rule {}: repeated rule_identifier {}", position + 1, rule.rule_identifier));
        }
        // Keep the rule - Purpose: Used when no error exists
        rules.push(rule);
    }
    // Refuse a table with any error - Purpose: A half-loaded table would hide hits
    if !errors.is_empty() {
        // Return them all - Purpose: One run shows every problem
        return Err(error_model_configuration("the rule table is invalid", errors));
    }
    // Return the table - Purpose: Ready to match
    Ok(RuleTable { rule_table_version, rule_table_date, rules })
}
