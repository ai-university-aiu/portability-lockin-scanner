// Import the finding type - Purpose: The hits
use crate::matching::Finding;
// Import the rule types - Purpose: Version, platforms and severities
use crate::rule_table::{Platform, RuleTable, Severity};
// Import the serializer - Purpose: The report is JSON
use serde::Serialize;
// Import the ordered map - Purpose: Stable group order
use std::collections::BTreeMap;

// Set the limitation sentence - Purpose: A clean result never claims full portability
pub const REPORT_LIMITATION: &str = "Only the constructs listed in the rule table were looked for; a clean result does not prove that the project is portable.";

// Derive common behaviors - Purpose: Written into the report
#[derive(Debug, Clone, Serialize)]
// Define one unread file - Purpose: Never skip silently
pub struct UnreadableFile {
    // The file - Purpose: Which one
    pub file: String,
    // The reason - Purpose: Why
    pub reason: String,
}

// Derive common behaviors - Purpose: Written into the report
#[derive(Debug, Clone, Serialize)]
// Define the counts for one vendor - Purpose: Grouped summary
pub struct PlatformGroup {
    // The vendor - Purpose: Which one
    pub platform: Platform,
    // Blocker count - Purpose: Exit costs that fail the gate
    pub blockers: usize,
    // Warning count - Purpose: Exit costs to watch
    pub warnings: usize,
    // Note count - Purpose: Information
    pub notes: usize,
}

// Derive common behaviors - Purpose: Written as JSON
#[derive(Debug, Clone, Serialize)]
// Define the report - Purpose: The whole result, with no clock time
pub struct Report {
    // The report shape version - Purpose: Readers check it
    pub schema_version: String,
    // The program version - Purpose: Trace the result
    pub tool_version: String,
    // The rule table version - Purpose: Trace the rules
    pub rule_table_version: String,
    // The rule table date - Purpose: Show staleness
    pub rule_table_date: String,
    // The final name of the scanned location - Purpose: The same on every platform
    pub root_location: String,
    // The move target or null - Purpose: How hits were counted
    pub target_platform: Option<Platform>,
    // How many files were read - Purpose: Show coverage
    pub files_scanned: usize,
    // The files not read - Purpose: Never skip silently
    pub unreadable_files: Vec<UnreadableFile>,
    // The hits - Purpose: The list
    pub findings: Vec<Finding>,
    // The counts by vendor - Purpose: Summary
    pub platform_groups: Vec<PlatformGroup>,
    // pass or fail - Purpose: The gate
    pub verdict: String,
    // The limitation sentence - Purpose: Honest claim
    pub limitation_statement: String,
}

// Define a function called report_build - Purpose: Count the hits and decide the verdict
pub fn report_build(path: &str, target: Option<Platform>, files_scanned: usize, findings: Vec<Finding>, unreadable_files: Vec<UnreadableFile>, table: &RuleTable) -> Report {
    // Start the groups - Purpose: One per vendor with hits
    let mut groups = BTreeMap::new();
    // Loop over hits that count - Purpose: Leave out those that work on the target
    for finding in findings.iter().filter(|finding| !finding.works_on_target) {
        // Get the group - Purpose: Create it on first use
        let group = groups.entry(finding.platform).or_insert(PlatformGroup { platform: finding.platform, blockers: 0, warnings: 0, notes: 0 });
        // Count by severity - Purpose: Three counters
        match finding.severity {
            // Blocker - Purpose: Count it
            Severity::Blocker => group.blockers += 1,
            // Warning - Purpose: Count it
            Severity::Warning => group.warnings += 1,
            // Note - Purpose: Count it
            Severity::Note => group.notes += 1,
        }
    }
    // Decide the verdict - Purpose: Any counted blocker fails
    let verdict = if groups.values().any(|group| group.blockers > 0) { "fail" } else { "pass" };
    // Assemble the report - Purpose: No clock time, so bytes repeat
    Report { schema_version: "1".to_string(), tool_version: env!("CARGO_PKG_VERSION").to_string(), rule_table_version: table.rule_table_version.clone(), rule_table_date: table.rule_table_date.clone(), root_location: crate::location::location_final_name(path), target_platform: target, files_scanned, unreadable_files, findings, platform_groups: groups.into_values().collect(), verdict: verdict.to_string(), limitation_statement: REPORT_LIMITATION.to_string() }
}
