// Import the reader chooser - Purpose: Every reader behind one door
use portability_lockin_scanner::project::project_read_units;
// Import the matcher - Purpose: Matching must survive any unit
use portability_lockin_scanner::matching::matching_match_unit;
// Import the rules - Purpose: The shipped table
use portability_lockin_scanner::rule_table::rule_table_parse;
// Import the property tools - Purpose: Generated inputs
use proptest::prelude::*;

// Define a helper that reads and matches - Purpose: Must never panic
fn run(name: &str, bytes: &[u8]) -> Option<usize> {
    // Load the rules - Purpose: Shipped table
    let table = rule_table_parse(include_bytes!("../rules/rules.json")).unwrap();
    // Start the list - Purpose: Collect
    let mut found = Vec::new();
    // Read, then match every unit - Purpose: An error is an acceptable answer
    project_read_units(name, bytes).ok()?.iter().for_each(|unit| matching_match_unit(unit, &table, name, true, &mut found));
    // Return the count - Purpose: For determinism checks
    Some(found.len())
}

// Declare the properties - Purpose: Many generated inputs
proptest! {
    // Arbitrary bytes - Purpose: No reader crashes
    #[test]
    // Check all kinds - Purpose: Raw bytes
    fn no_bytes_make_a_reader_crash(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        // Run every reader - Purpose: Only a panic would fail
        ["a.sql", "a.py", "a.yaml", "a.ipynb"].iter().for_each(|name| { run(name, &bytes); });
    }

    // Text built from the marks that matter - Purpose: Reach deep reader states
    #[test]
    // Check all kinds - Purpose: Same answer twice
    fn marks_never_crash_and_repeat(text in "([-#/*'\"`\\[\\](){}:&|>%!;.,= \n\\\\]|create|model|import|from|gs://|é){0,80}") {
        // Run every reader twice - Purpose: Determinism
        for name in ["a.sql", "a.py", "a.yaml"] {
            // Compare - Purpose: Equal results
            prop_assert_eq!(run(name, text.as_bytes()), run(name, text.as_bytes()));
        }
        // Wrap the text as a notebook cell - Purpose: Reach the cell splitter
        run("a.ipynb", serde_json::json!({"cells": [{"cell_type": "code", "source": text}]}).to_string().as_bytes());
    }

    // Anything inside a quoted SQL string - Purpose: Strings never make a statement hit
    #[test]
    // Check statement rules - Purpose: Only string rules could apply
    fn keywords_inside_strings_never_block(body in "(create|model|options|unload|predict| ){0,20}") {
        // Run - Purpose: A select of a string
        prop_assert_eq!(run("a.sql", format!("select '{body}'").as_bytes()), Some(0));
    }
}
