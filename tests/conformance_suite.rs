// Import the process runner - Purpose: Test the built program itself
use std::process::Command;

// Mark a test - Purpose: Run by cargo
#[test]
// Run every case byte for byte - Purpose: The fixed contract for every build and wrapper
fn test_conformance_cases() {
    // Find the folders - Purpose: Cases and inputs
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance");
    // List the cases in order - Purpose: Stable reporting
    let mut cases: Vec<_> = std::fs::read_dir(root.join("cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Require the suite to exist - Purpose: An empty folder must not pass
    assert!(cases.len() >= 12);
    // Loop over cases - Purpose: Each is a command and its exact answers
    for case in cases {
        // Read the description - Purpose: Arguments and exit code
        let description: serde_json::Value = serde_json::from_slice(&std::fs::read(case.join("case.json")).unwrap()).unwrap();
        // Take the arguments - Purpose: Strings
        let arguments: Vec<&str> = description["arguments"].as_array().unwrap().iter().map(|value| value.as_str().unwrap()).collect();
        // Run the program in the inputs folder - Purpose: Relative paths only
        let result = Command::new(env!("CARGO_BIN_EXE_portability_lockin_scanner")).args(&arguments).current_dir(root.join("inputs")).output().unwrap();
        // Compare the exit code - Purpose: Exact
        assert_eq!(result.status.code(), description["exit_code"].as_i64().map(|code| code as i32), "{}", case.display());
        // Compare the output bytes - Purpose: Exact
        assert_eq!(String::from_utf8_lossy(&result.stdout), std::fs::read_to_string(case.join("expected_output")).unwrap(), "{}", case.display());
        // Compare the error bytes - Purpose: Exact
        assert_eq!(String::from_utf8_lossy(&result.stderr), std::fs::read_to_string(case.join("expected_error")).unwrap(), "{}", case.display());
    }
}
