// Define the program entry point - Purpose: Read arguments, run the command and exit with its code
fn main() {
    // Gather the arguments after the program name - Purpose: The library receives only the user's words
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|value| value.to_string_lossy().into_owned()).collect();
    // Silence the default panic printout - Purpose: An internal failure is reported as an error response instead
    std::panic::set_hook(Box::new(|_| {}));
    // Run the command and catch any panic - Purpose: An unexpected failure must give exit code four
    let code = std::panic::catch_unwind(|| portability_lockin_scanner::command_line::command_line_main(&arguments)).unwrap_or_else(|_| portability_lockin_scanner::command_line::command_line_internal_error());
    // Leave with the code - Purpose: Build servers read it
    std::process::exit(code);
}
