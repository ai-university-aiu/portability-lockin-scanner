// Import the run function - Purpose: Drive the program inside the test
use portability_lockin_scanner::command_line::command_line_run;
// Import the storage interface - Purpose: Any storage can be used
use portability_lockin_scanner::storage_adapter::StorageAdapter;

// Define a function called common_run - Purpose: Run a command and capture code, output and errors
pub fn common_run(storage: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String, String) {
    // Own the arguments - Purpose: The run function takes strings
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Start the capture buffers - Purpose: Standard output and error
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    // Run - Purpose: No process is started
    let code = command_line_run(&owned, storage, &mut output, &mut errors);
    // Return the three results - Purpose: Tests check them
    (code, String::from_utf8(output).unwrap(), String::from_utf8(errors).unwrap())
}

// Allow it to be unused - Purpose: Not every test file reads the examples
#[allow(dead_code)]
// Define a function called common_inputs - Purpose: Find the shipped example projects
pub fn common_inputs() -> String {
    // Join from the crate folder - Purpose: Tests run from anywhere
    format!("{}/conformance/inputs", env!("CARGO_MANIFEST_DIR"))
}
