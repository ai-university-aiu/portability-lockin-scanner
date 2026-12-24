// Import the finding type - Purpose: One line per hit
use crate::matching::{matching_clean_text, Finding};
// Import the report type - Purpose: What is rendered
use crate::report::Report;
// Import the serializer - Purpose: Names in text output
use serde::Serialize;

// Define a function called report_writer_word - Purpose: The published word for a platform or severity
fn report_writer_word<T: Serialize>(value: &T) -> String {
    // Serialize and drop the quotes - Purpose: One source for every spelling
    serde_json::to_string(value).unwrap_or_default().trim_matches('"').to_string()
}

// Define a function called report_writer_json - Purpose: Render the report as indented JSON
pub fn report_writer_json(report: &Report) -> String {
    // Serialize with a final line break - Purpose: A well-formed text file
    format!("{}\n", serde_json::to_string_pretty(report).unwrap_or_default())
}

// Define a function called report_writer_text - Purpose: Render the report for people, grouped by vendor
pub fn report_writer_text(report: &Report) -> String {
    // Start with the rule table line, without control characters - Purpose: Every output names it
    let mut text = format!("rule table {} dated {}\n", matching_clean_text(&report.rule_table_version), report.rule_table_date);
    // Loop over vendor groups - Purpose: Exit costs first
    for group in &report.platform_groups {
        // Write the heading - Purpose: Counts for the vendor
        text.push_str(&format!("\n{}: blockers {}, warnings {}, notes {}\n", report_writer_word(&group.platform), group.blockers, group.warnings, group.notes));
        // Write its hits - Purpose: Only those that count
        report.findings.iter().filter(|finding| finding.platform == group.platform && !finding.works_on_target).for_each(|finding| text.push_str(&report_writer_line(finding, &report_writer_word(&finding.severity))));
    }
    // Test for hits that keep working - Purpose: Shown apart
    if report.findings.iter().any(|finding| finding.works_on_target) {
        // Write the heading - Purpose: These are not exit costs
        text.push_str("\nworks_on_target:\n");
        // Write them - Purpose: Still listed
        report.findings.iter().filter(|finding| finding.works_on_target).for_each(|finding| text.push_str(&report_writer_line(finding, "works_on_target")));
    }
    // Loop over unread files - Purpose: Never skip silently
    for unread in &report.unreadable_files {
        // Write one line - Purpose: File and reason
        text.push_str(&format!("\nunreadable: {}: {}", unread.file, unread.reason));
    }
    // Write the summary - Purpose: Verdict and honest claim
    text.push_str(&format!("\nfiles scanned: {}, unreadable: {}\nverdict: {}\n{}\n", report.files_scanned, report.unreadable_files.len(), report.verdict, report.limitation_statement));
    // Return the text - Purpose: Finished
    text
}

// Define a function called report_writer_line - Purpose: Render one hit
fn report_writer_line(finding: &Finding, label: &str) -> String {
    // Name the cell when there is one - Purpose: Notebook places
    let cell = finding.cell.map(|number| format!("cell {number}:")).unwrap_or_default();
    // Mark an unverified rule - Purpose: Honest evidence
    let unverified = if finding.verified { "" } else { " [unverified rule]" };
    // Return two lines, cleaning the note from the rule table - Purpose: Place and match, then the cost
    format!("  {label} {}:{cell}{}:{} {} \"{}\"{unverified}\n    {}\n", finding.file, finding.line, finding.column, finding.rule_identifier, finding.matched_text, finding.exit_cost_note.replace(char::is_control, " "))
}
