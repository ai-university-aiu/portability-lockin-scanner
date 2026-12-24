// Import the error type - Purpose: An unreadable root stops the scan
use crate::error_model::Outcome;
// Import the matcher - Purpose: Apply rules to units
use crate::matching::{matching_apply_target, matching_clean_text, matching_match_unit, matching_printable, Finding};
// Import the readers - Purpose: One per input kind
use crate::{notebook_reader::notebook_reader_read, pipeline_reader::pipeline_reader_read, python_reader::python_reader_read, structured_query_reader::structured_query_reader_read};
// Import the report builder - Purpose: The result of a scan
use crate::report::{report_build, Report, UnreadableFile};
// Import the rule types - Purpose: The rules and the target
use crate::rule_table::{Platform, RuleTable};
// Import the storage interface and limits - Purpose: Read through any platform
use crate::storage_adapter::{StorageAdapter, STORAGE_FILE_COUNT_LIMIT, STORAGE_FILE_SIZE_LIMIT};
// Import the unit type - Purpose: Readers return it
use crate::text_unit::TextUnit;

// Define the scan choices - Purpose: What the user asked for
pub struct ScanOptions {
    // The project location - Purpose: What to scan
    pub path: String,
    // The move target, if any - Purpose: Which hits count
    pub target_platform: Option<Platform>,
    // Whether comments are matched - Purpose: Off by default
    pub include_comments: bool,
}

// Define a function called project_is_scanned_name - Purpose: Tell which files a reader understands
pub fn project_is_scanned_name(name: &str) -> bool {
    // Compare the lowercase ending - Purpose: Letter case of endings varies
    [".sql", ".yaml", ".yml", ".ipynb", ".py"].iter().any(|ending| name.to_ascii_lowercase().ends_with(ending))
}

// Define a function called project_read_units - Purpose: Choose the reader by file ending
pub fn project_read_units(name: &str, bytes: &[u8]) -> Result<Vec<TextUnit>, String> {
    // Lower the name - Purpose: Letter case of endings varies
    let lower = name.to_ascii_lowercase();
    // Read a notebook from bytes - Purpose: It checks its own JSON
    if lower.ends_with(".ipynb") {
        // Read it - Purpose: Code cells only
        return notebook_reader_read(bytes);
    }
    // Require UTF-8 text - Purpose: Never guess an encoding
    let text = std::str::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())?;
    // Drop a byte order mark - Purpose: Some editors add one
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Choose by ending - Purpose: SQL, Python or YAML
    if lower.ends_with(".sql") {
        // Read SQL - Purpose: Statements and strings
        structured_query_reader_read(text)
    // Otherwise test for Python - Purpose: Its own reader
    } else if lower.ends_with(".py") {
        // Read Python - Purpose: Imports, calls and strings
        python_reader_read(text)
    } else {
        // Read YAML - Purpose: Key paths and values
        pipeline_reader_read(text)
    }
}

// Define a function called project_scan_folder - Purpose: Scan every file and build the report
pub fn project_scan_folder(storage: &dyn StorageAdapter, options: &ScanOptions, table: &RuleTable) -> Outcome<Report> {
    // List the files - Purpose: An unreadable root stops here
    let mut entries = storage.list_files(&options.path)?;
    // Keep problems and understood files - Purpose: Other files are not project inputs
    entries.retain(|entry| entry.problem.is_some() || project_is_scanned_name(&entry.relative));
    // Sort by path - Purpose: The same order on every platform
    entries.sort_by(|left, right| left.relative.cmp(&right.relative));
    // Start the results - Purpose: Findings, problems and a count
    let (mut findings, mut unreadable, mut scanned) = (Vec::<Finding>::new(), Vec::new(), 0usize);
    // Name the refusal of too many files - Purpose: Never skip silently
    if entries.len() > STORAGE_FILE_COUNT_LIMIT {
        // Record it - Purpose: The rest is not scanned
        unreadable.push(UnreadableFile { file: ".".to_string(), reason: "more than 100000 files; the rest were not scanned".to_string() });
        // Cut the list - Purpose: Keep the limit
        entries.truncate(STORAGE_FILE_COUNT_LIMIT);
    }
    // Loop over the entries - Purpose: One file at a time
    for entry in entries {
        // Read and understand the file - Purpose: Each failure names a reason
        let result = match entry.problem {
            // Listed problem - Purpose: Pass it on
            Some(reason) => Err(reason),
            // Readable entry - Purpose: Read, check the size, parse
            None => storage.read_bytes(&entry.address, STORAGE_FILE_SIZE_LIMIT).map_err(|error| error.message).and_then(|bytes| if bytes.len() as u64 > STORAGE_FILE_SIZE_LIMIT { Err("the file is over 5242880 bytes".to_string()) } else { project_read_units(&entry.relative, &bytes) }),
        };
        // Clean the path - Purpose: Names can hold control characters
        let file = matching_printable(&entry.relative);
        // Match or record - Purpose: Continue with the rest either way
        match result {
            // Units - Purpose: Apply every rule
            Ok(units) => {
                // Count the file - Purpose: Reported
                scanned += 1;
                // Loop over the units - Purpose: Match each
                units.iter().for_each(|unit| matching_match_unit(unit, table, &file, options.include_comments, &mut findings));
            }
            // Problem - Purpose: Name the file
            Err(reason) => unreadable.push(UnreadableFile { file, reason: matching_clean_text(&reason) }),
        }
    }
    // Mark hits that keep working - Purpose: Apply the move target
    matching_apply_target(&mut findings, options.target_platform);
    // Sort the findings - Purpose: Deterministic output
    findings.sort_by(|left, right| (&left.file, left.cell, left.line, left.column, &left.rule_identifier).cmp(&(&right.file, right.cell, right.line, right.column, &right.rule_identifier)));
    // Build the report - Purpose: Group and judge
    Ok(report_build(&options.path, options.target_platform, scanned, findings, unreadable, table))
}
