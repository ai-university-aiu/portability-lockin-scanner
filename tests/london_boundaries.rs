// Include the shared helpers - Purpose: One way to run commands
mod common;
// Import the helper - Purpose: Run against mocks
use common::common_run;
// Import the error helpers - Purpose: Mocks fail like real adapters
use portability_lockin_scanner::error_model::{error_model_unreadable, Outcome};
// Import the storage interface - Purpose: The seam being mocked
use portability_lockin_scanner::storage_adapter::{Entry, StorageAdapter};
// Import the interior mutability cell - Purpose: Record calls
use std::cell::RefCell;

// Define the mock storage - Purpose: Scripted files and a record of calls
#[derive(Default)]
// The mock - Purpose: No file system is touched
struct MockStorage {
    // Files by address; None fails to read - Purpose: Scripted content
    files: Vec<(&'static str, Option<&'static str>)>,
    // Every write - Purpose: Check what the writer receives
    writes: RefCell<Vec<(String, Vec<u8>)>>,
    // Every call - Purpose: Check order
    calls: RefCell<Vec<String>>,
}

// Implement the mock - Purpose: Answer from the script
impl StorageAdapter for MockStorage {
    // List the scripted project files - Purpose: Everything but the rules
    fn list_files(&self, root: &str) -> Outcome<Vec<Entry>> {
        // Record the call - Purpose: Order check
        self.calls.borrow_mut().push(format!("list {root}"));
        // Return entries - Purpose: In script order, which is not sorted
        Ok(self.files.iter().map(|(name, _)| Entry { relative: name.to_string(), address: name.to_string(), problem: None }).collect())
    }
    // Read a scripted file or the real rules - Purpose: Rules come through the same seam
    fn read_bytes(&self, address: &str, _limit: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Order check
        self.calls.borrow_mut().push(format!("read {address}"));
        // Serve the rules - Purpose: The shipped table
        if address == "rules.json" {
            // Return them - Purpose: Done
            return Ok(include_bytes!("../rules/rules.json").to_vec());
        }
        // Serve the script or fail - Purpose: Simulate an unreadable file
        self.files.iter().find(|(name, _)| *name == address).and_then(|(_, text)| *text).map(|text| text.as_bytes().to_vec()).ok_or_else(|| error_model_unreadable("cannot be read: permission denied"))
    }
    // Record a write - Purpose: Inspect later
    fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Keep it - Purpose: Inspect later
        self.writes.borrow_mut().push((address.to_string(), bytes.to_vec()));
        // Succeed - Purpose: Done
        Ok(())
    }
}

// Define the scan arguments - Purpose: Shared by tests
const SCAN: [&str; 5] = ["scan", "--path", "project", "--rules", "rules.json"];
// Define a blocker file - Purpose: Shared by tests
const BLOCKER: &str = "import sagemaker";

// Mark a test - Purpose: Run by cargo
#[test]
// Check the precedence of exit codes - Purpose: Configuration, then unreadable, then finding
fn test_dispatcher_exit_code_precedence() {
    // Script a blocker and an unreadable file - Purpose: Both apply
    let both = MockStorage { files: vec![("z.py", Some(BLOCKER)), ("a.py", None)], ..Default::default() };
    // Unreadable wins over finding - Purpose: Three
    assert_eq!(common_run(&both, &SCAN).0, 3);
    // Configuration wins over everything and nothing is listed - Purpose: Two
    let bad = MockStorage { files: vec![("a.py", None)], ..Default::default() };
    // Run with an unknown target - Purpose: Bad option value
    assert!(common_run(&bad, &[&SCAN[..], &["--target_platform", "mars"]].concat()).0 == 2 && bad.calls.borrow().is_empty());
    // A finding alone - Purpose: One
    assert_eq!(common_run(&MockStorage { files: vec![("a.py", Some(BLOCKER))], ..Default::default() }, &SCAN).0, 1);
    // Nothing - Purpose: Zero
    assert_eq!(common_run(&MockStorage::default(), &SCAN).0, 0);
    // An internal failure - Purpose: Four
    assert_eq!(portability_lockin_scanner::command_line::command_line_internal_error(), 4);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the order of calls - Purpose: Rules first, then files sorted by name
fn test_rules_load_before_files_are_read_in_sorted_order() {
    // Script two files out of order - Purpose: The scanner must sort
    let storage = MockStorage { files: vec![("b.sql", Some("select 1")), ("a.sql", Some("select 1")), ("skip.txt", Some(""))], ..Default::default() };
    // Run - Purpose: Success
    common_run(&storage, &SCAN);
    // Check the calls - Purpose: The text file is never read
    assert_eq!(*storage.calls.borrow(), ["read rules.json", "list project", "read a.sql", "read b.sql"]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the writer - Purpose: One complete report is written
fn test_report_writer_receives_one_complete_report() {
    // Script one blocker - Purpose: Content to report
    let storage = MockStorage { files: vec![("a.py", Some(BLOCKER))], ..Default::default() };
    // Run the report command - Purpose: Writes through the mock
    let code = common_run(&storage, &["report", "--path", "project", "--rules", "rules.json", "--report_file", "out.json"]).0;
    // Take the writes - Purpose: Inspect
    let writes = storage.writes.borrow();
    // Parse the written bytes - Purpose: Must be JSON
    let report: serde_json::Value = serde_json::from_slice(&writes[0].1).unwrap();
    // Check - Purpose: One write with the verdict
    assert!(code == 1 && writes.len() == 1 && writes[0].0 == "out.json" && report["verdict"] == "fail");
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check inputs are not overwritten - Purpose: The rule table and project kinds are refused
fn test_report_refuses_to_overwrite_an_input() {
    // Loop over bad targets - Purpose: The table and a project file name
    for target in ["rules.json", "train.sql"] {
        // Start a mock - Purpose: Watch writes
        let storage = MockStorage::default();
        // Run - Purpose: Configuration error and no write
        assert!(common_run(&storage, &["report", "--path", "project", "--rules", "rules.json", "--report_file", target]).0 == 2 && storage.writes.borrow().is_empty());
    }
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the file count limit and log levels - Purpose: The refusal is named
fn test_too_many_files_is_named_and_logged() {
    // Define a lister of too many files - Purpose: One past the limit
    struct Many(MockStorage);
    // Implement it - Purpose: Delegate reads
    impl StorageAdapter for Many {
        // List many names - Purpose: Exceed the limit
        fn list_files(&self, _root: &str) -> Outcome<Vec<Entry>> {
            // Build them - Purpose: All empty SQL files
            Ok((0..100_001).map(|number| Entry { relative: format!("{number:06}.sql"), address: "empty.sql".to_string(), problem: None }).collect())
        }
        // Read - Purpose: Delegate
        fn read_bytes(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
            // Delegate - Purpose: Script
            self.0.read_bytes(address, limit)
        }
        // Write - Purpose: Delegate
        fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
            // Delegate - Purpose: Script
            self.0.write_bytes(address, bytes)
        }
    }
    // Run with warnings on - Purpose: The error stream names it
    let (code, output, errors) = common_run(&Many(MockStorage { files: vec![("empty.sql", Some(""))], ..Default::default() }), &[&SCAN[..], &["--log_level", "debug"]].concat());
    // Check - Purpose: Refused past the limit
    assert!(code == 3 && output.contains("files scanned: 100000") && errors.contains("more than 100000 files") && errors.contains("debug:") && errors.contains("information:"));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check command line mistakes and help - Purpose: Two for mistakes, zero for help
fn test_bad_option_is_two_and_help_is_zero() {
    // Run - Purpose: An unknown option, a missing option and help
    let codes = [common_run(&MockStorage::default(), &["scan", "--nonsense"]).0, common_run(&MockStorage::default(), &["scan"]).0, common_run(&MockStorage::default(), &["--help"]).0];
    // Check - Purpose: Documented codes
    assert_eq!(codes, [2, 2, 0]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check terminal safety - Purpose: Control characters are removed and long text cut
fn test_matched_text_is_cleaned_and_cut() {
    // Script a hostile address - Purpose: Escape byte and great length
    let storage = MockStorage { files: vec![("a.py", Some("x = 'gs://\u{1b}[2Jaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'"))], ..Default::default() };
    // Run as JSON - Purpose: Read the field
    let report: serde_json::Value = serde_json::from_str(&common_run(&storage, &[&SCAN[..], &["--output_format", "json"]].concat()).1).unwrap();
    // Take the text - Purpose: Inspect
    let text = report["findings"][0]["matched_text"].as_str().unwrap();
    // Check - Purpose: No controls and at most 120 characters
    assert!(!text.chars().any(char::is_control) && text.chars().count() == 120);
}

// Build this test only without cloud storage - Purpose: The default build refuses cloud addresses
#[cfg(not(feature = "cloud_storage"))]
// Mark a test - Purpose: Run by cargo
#[test]
// Check the refusal - Purpose: Exit three naming the features
fn test_default_build_refuses_cloud_addresses() {
    // Run with a cloud path - Purpose: Real local-only storage
    let (code, _, errors) = common_run(&portability_lockin_scanner::command_line::LocalOnly, &["scan", "--path", "gs://bucket/x", "--rules", &format!("{}/rules/rules.json", env!("CARGO_MANIFEST_DIR"))]);
    // Check - Purpose: Plain message
    assert!(code == 3 && errors.contains("feature google_cloud"));
}
