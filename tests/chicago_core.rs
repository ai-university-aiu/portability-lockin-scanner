// Include the shared helpers - Purpose: One way to run commands
mod common;
// Import the helpers - Purpose: Run and find inputs
use common::{common_inputs, common_run};
// Import the matcher - Purpose: Real matching on real units
use portability_lockin_scanner::matching::{matching_match_unit, Finding};
// Import the file reading - Purpose: Real readers
use portability_lockin_scanner::project::project_read_units;
// Import the rules - Purpose: The shipped starter table
use portability_lockin_scanner::rule_table::{rule_table_parse, RuleTable, Severity};
// Import the local storage - Purpose: Real files
use portability_lockin_scanner::storage_adapter::LocalStorage;

// Define the starter table loader - Purpose: Every test uses the real rules
fn starter() -> RuleTable {
    // Parse the shipped file - Purpose: It must be valid
    rule_table_parse(include_bytes!("../rules/rules.json")).unwrap()
}

// Define a helper that reads and matches text - Purpose: One line per test case
fn hits(name: &str, text: &str, comments: bool) -> Vec<Finding> {
    // Start the list - Purpose: Collect
    let mut found = Vec::new();
    // Read and match every unit - Purpose: The real pipeline for one file
    project_read_units(name, text.as_bytes()).unwrap().iter().for_each(|unit| matching_match_unit(unit, &starter(), name, comments, &mut found));
    // Return them - Purpose: Tests inspect them
    found
}

// Define a helper listing rule names - Purpose: Compact checks
fn names(found: &[Finding]) -> Vec<&str> {
    // Take each identifier - Purpose: In order
    found.iter().map(|finding| finding.rule_identifier.as_str()).collect()
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the transform clause - Purpose: It is a warning about restricted export, never a claim of no export
fn test_transform_clause_is_a_warning() {
    // Match a model statement with the clause - Purpose: Real SQL
    let found = hits("a.sql", "CREATE MODEL m TRANSFORM (age) OPTIONS (model_type='x') AS SELECT 1", false);
    // Find the clause hit - Purpose: By name
    let clause = found.iter().find(|finding| finding.rule_identifier == "bigquery_machine_learning_transform_clause").unwrap();
    // Check weight and wording - Purpose: The corrected claim
    assert!(clause.severity == Severity::Warning && clause.exit_cost_note.contains("can be exported only with restrictions"));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check a statement over several lines - Purpose: Reported at its first word
fn test_bigquery_model_statement_over_several_lines_is_a_blocker() {
    // Match it - Purpose: Mixed case and line breaks
    let found = hits("a.sql", "select 1;\n  create or replace\nModel m\noptions (x=1)\nas select 1;", false);
    // Check place and weight - Purpose: Line two, column three
    assert_eq!((found.len(), found[0].line, found[0].column, found[0].severity), (1, 2, 3, Severity::Blocker));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the Redshift form - Purpose: It must not be called Google
fn test_redshift_model_statement_is_not_reported_as_google() {
    // Match it - Purpose: The documented syntax
    let found = hits("a.sql", "CREATE MODEL c FROM t TARGET y FUNCTION f IAM_ROLE default SETTINGS (S3_BUCKET 'b')", false);
    // Check the single rule - Purpose: Amazon only
    assert_eq!(names(&found), ["redshift_machine_learning_create_model"]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check comments in three languages - Purpose: Skipped by default
fn test_comment_is_skipped_unless_asked_for() {
    // Loop over the languages - Purpose: SQL, YAML and Python
    for (name, text) in [("a.sql", "/* gs://b/x */ select 1"), ("a.yaml", "k: v # gs://b/x"), ("a.py", "# import sagemaker\n")] {
        // Check both settings - Purpose: Only the option reports it
        assert_eq!((hits(name, text, false).len(), hits(name, text, true).len()), (0, 1), "{name}");
    }
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check keywords inside a string - Purpose: Data is not a statement
fn test_keyword_inside_a_string_does_not_match_a_statement_rule() {
    // Match a string holding the words - Purpose: And a quoted name
    assert!(hits("a.sql", "select 'create model options', `create`, model, options from t", false).is_empty());
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the pipeline example - Purpose: Address and image with lines
fn test_pipeline_storage_address_and_vendor_image_are_found() {
    // Match a pipeline - Purpose: One image, one address inside a flag, one in a block
    let found = hits("p.yaml", "image: us-docker.pkg.dev/vertex-ai/training/x:latest\nargs: [--in=gs://b/a]\nrun: | # copy\n  cp s3://b/a .\n", false);
    // Check names and lines - Purpose: All three
    assert_eq!(found.iter().map(|finding| (finding.line, finding.rule_identifier.as_str())).collect::<Vec<_>>(), [(1, "vertex_prebuilt_container_image"), (2, "google_cloud_storage_address"), (4, "amazon_simple_storage_address")]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check aliases are not expanded - Purpose: A small file cannot grow without bound
fn test_alias_bomb_is_scanned_once() {
    // Build nested aliases - Purpose: Would be huge if expanded
    let mut text = "a0: &a0 [gs://b/x, gs://b/y]\n".to_string();
    // Add ten levels - Purpose: Each repeats the level before
    (1..10).for_each(|level| text.push_str(&format!("a{level}: &a{level} [{}]\n", vec![format!("*a{}", level - 1); 9].join(", "))));
    // Check only the written addresses count - Purpose: Two
    assert_eq!(hits("a.yaml", &text, false).len(), 2);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check notebook cells - Purpose: Outputs and text cells are never scanned
fn test_notebook_outputs_are_never_scanned() {
    // Build a notebook - Purpose: Addresses in a text cell, an output, a shell line and code
    let notebook = r#"{"cells":[{"cell_type":"markdown","source":"gs://a/m"},{"cell_type":"code","outputs":[{"text":"gs://a/out"}],"source":["!gsutil cp gs://a/shell .\n","if True:\n","    %matplotlib inline\n","x = 's3://a/code'\n"]},{"cell_type":"code","source":["%%time\n","import sagemaker\n"]},{"cell_type":"code","source":"%%bash\necho abfss://c/bash\n"}]}"#;
    // Match it - Purpose: Real reader
    let found = hits("n.ipynb", notebook, false);
    // Check cells and lines - Purpose: Only code is reported
    assert_eq!(found.iter().map(|finding| (finding.cell, finding.line, finding.matched_text.as_str())).collect::<Vec<_>>(), [(Some(2), 1, "gs://a/shell"), (Some(2), 4, "s3://a/code"), (Some(3), 2, "sagemaker"), (Some(4), 2, "abfss://c/bash")]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check SQL magic cells - Purpose: Read as SQL with the right line
fn test_sql_magic_cell_is_read_as_sql() {
    // Match it - Purpose: A model statement under a magic
    let found = hits("n.ipynb", r#"{"cells":[{"cell_type":"code","source":"%%bigquery\nCREATE MODEL m\nOPTIONS(x=1)"}]}"#, false);
    // Check both hits - Purpose: Magic on line one, statement on line two
    assert_eq!(found.iter().map(|finding| finding.line).collect::<Vec<_>>(), [1, 2]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the move target - Purpose: It changes the verdict
fn test_target_platform_changes_the_verdict() {
    // Point at the Google example - Purpose: Only Google constructs
    let (path, rules) = (format!("{}/example_project", common_inputs()), format!("{}/rules.json", common_inputs()));
    // Run for each target - Purpose: Stay, move, and the short Azure spelling
    let codes: Vec<i32> = ["google_cloud", "microsoft_azure", "azure", "open_source"].iter().map(|target| common_run(&LocalStorage, &["scan", "--path", &path, "--rules", &rules, "--target_platform", target]).0).collect();
    // Check - Purpose: Staying passes, leaving fails
    assert_eq!(codes, [0, 1, 1, 1]);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check determinism and the report file - Purpose: Same bytes twice and the same as scan output
fn test_same_input_gives_identical_bytes() {
    // Prepare places - Purpose: A file in the build folder
    let (path, rules, file) = (format!("{}/move_project", common_inputs()), format!("{}/rules.json", common_inputs()), format!("{}/identical_report.json", env!("CARGO_TARGET_TMPDIR")));
    // Write the report - Purpose: The report command
    assert_eq!(common_run(&LocalStorage, &["report", "--path", &path, "--rules", &rules, "--report_file", &file]).0, 1);
    // Scan twice as JSON - Purpose: With a trailing slash on the second
    let first = common_run(&LocalStorage, &["scan", "--path", &path, "--rules", &rules, "--output_format", "json"]).1;
    // The second scan - Purpose: Same folder written differently
    let second = common_run(&LocalStorage, &["scan", "--path", &format!("{path}/"), "--rules", &rules, "--output_format", "json"]).1;
    // Compare all three - Purpose: Byte equality
    assert!(first == second && first == std::fs::read_to_string(&file).unwrap());
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check a broken file - Purpose: Named, the rest scanned, exit three
fn test_broken_notebook_gives_exit_three_and_scan_continues() {
    // Run on the broken project - Purpose: Three bad files and one good one
    let (code, output, _) = common_run(&LocalStorage, &["scan", "--path", &format!("{}/broken_project", common_inputs()), "--rules", &format!("{}/rules.json", common_inputs())]);
    // Check code, names and the surviving hit - Purpose: Nothing silent
    assert!(code == 3 && output.contains("unreadable: broken.ipynb") && output.contains("unreadable: repeated_key.yaml") && output.contains("google_cloud_storage_address"));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check size, depth, links and encoding - Purpose: Each refusal is named
fn test_limits_and_links_are_named() {
    // Make a fresh folder - Purpose: Inside the build folder
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("limits");
    // Remove any earlier one - Purpose: A clean start
    let _ = std::fs::remove_dir_all(&root);
    // Build a folder chain one level too deep - Purpose: Thirty three folders
    std::fs::create_dir_all(root.join(vec!["d"; 33].join("/"))).unwrap();
    // Write an oversized file - Purpose: One byte over
    std::fs::write(root.join("big.sql"), vec![b' '; 5_242_881]).unwrap();
    // Write a file that is not UTF-8 - Purpose: Never guessed
    std::fs::write(root.join("latin.py"), [0xff, 0xfe]).unwrap();
    // Write deep YAML and deep JSON - Purpose: Past sixty four levels
    std::fs::write(root.join("deep.yaml"), "[".repeat(65) + &"]".repeat(65)).unwrap();
    // Write the notebook - Purpose: Deep JSON
    std::fs::write(root.join("deep.ipynb"), "[".repeat(65) + &"]".repeat(65)).unwrap();
    // Add a link pointing outside - Purpose: Must not be followed
    std::os::unix::fs::symlink(format!("{}/example_project", common_inputs()), root.join("outside")).unwrap();
    // Scan - Purpose: Real walk
    let (code, output, _) = common_run(&LocalStorage, &["scan", "--path", root.to_str().unwrap(), "--rules", &format!("{}/rules.json", common_inputs())]);
    // Check each reason - Purpose: All named and nothing found through the link
    assert!(code == 3 && ["over 5242880 bytes", "not UTF-8", "deep.yaml: nesting", "deep.ipynb: the notebook", "deeper than 32 levels", "outside: a symbolic link"].iter().all(|reason| output.contains(reason)) && !output.contains("bigquery"), "{output}");
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check rule table errors - Purpose: All listed with exit two
fn test_invalid_rule_table_lists_every_error() {
    // Validate the bad table - Purpose: Seven planted mistakes
    let (code, _, errors) = common_run(&LocalStorage, &["validate", "--rules", &format!("{}/invalid_tables/invalid_rules.json", common_inputs())]);
    // Check several of them - Purpose: One run shows all
    assert!(code == 2 && ["snake_case", "pattern_kind", "platform", "severity", "repeated rule_identifier", "exit_cost_note"].iter().all(|word| errors.contains(word)));
    // Check a repeated key - Purpose: Refused
    assert_eq!(common_run(&LocalStorage, &["validate", "--rules", &format!("{}/invalid_tables/repeated_key_rules.json", common_inputs())]).0, 2);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check the starter table - Purpose: All vendors, and only the known rule lacks evidence
fn test_starter_table_covers_three_vendors_with_evidence() {
    // Load it - Purpose: Real file
    let table = starter();
    // Collect the vendors - Purpose: Distinct
    let vendors: std::collections::BTreeSet<_> = table.rules.iter().map(|rule| rule.platform).collect();
    // Collect unverified rules - Purpose: Honest marking
    let unverified: Vec<_> = table.rules.iter().filter(|rule| rule.evidence_address.is_none()).map(|rule| rule.rule_identifier.as_str()).collect();
    // Check - Purpose: Three vendors and one unverified rule
    assert_eq!((vendors.len(), unverified), (3, vec!["google_cloud_pipeline_components_import"]));
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check a column named model - Purpose: Clause words apart from each other are not a model statement
fn test_table_with_a_model_column_is_not_a_model_statement() {
    // Match an ordinary table statement - Purpose: It holds create, model and options apart
    assert!(hits("a.sql", "CREATE TABLE cars (model STRING) OPTIONS (description='x')", false).is_empty());
    // Keep the optional words - Purpose: Both forms are still model statements
    assert_eq!(hits("a.sql", "CREATE OR REPLACE MODEL m OPTIONS(x=1); CREATE MODEL IF NOT EXISTS n OPTIONS(x=1)", false).len(), 2);
}

// Mark a test - Purpose: Run by cargo
#[test]
// Check addresses inside SQL brackets - Purpose: An array literal is not a quoted name
fn test_address_inside_an_array_literal_is_found() {
    // Match an export statement - Purpose: The address sits in a list
    assert_eq!(names(&hits("a.sql", "LOAD DATA INTO t FROM FILES (uris = ['gs://b/x', 'gs://b/]y'])", false)), ["google_cloud_storage_address", "google_cloud_storage_address"]);
    // Keep bracket quoted names - Purpose: Never keywords
    assert!(hits("a.sql", "select [create model], [options] from t", false).is_empty());
}
