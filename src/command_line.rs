// Import the error helpers - Purpose: Exit codes and responses
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_response, error_model_unreadable, ErrorKind, Outcome, ScanError};
// Import the scan - Purpose: The main work
use crate::project::{project_scan_folder, ScanOptions};
// Import the writers - Purpose: Text and JSON output
use crate::report_writer::{report_writer_json, report_writer_text};
// Import the rule loading - Purpose: Rules come first
use crate::rule_table::{rule_table_parse, rule_table_platform_from_name, RuleTable};
// Import the storage interface and size limit - Purpose: Every location goes through it
use crate::storage_adapter::{StorageAdapter, STORAGE_FILE_SIZE_LIMIT};
// Import the argument parser - Purpose: Standard option handling
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the writer trait - Purpose: Tests capture output
use std::io::Write;

// Derive the parser - Purpose: Describe the program
#[derive(Parser)]
// Name the program - Purpose: Help and version text
#[command(name = "portability_lockin_scanner", version, about = "Lists vendor-only constructs in machine learning SQL, pipeline files, notebooks and Python.")]
// Define the top level - Purpose: One subcommand
struct Cli {
    // Mark the subcommand - Purpose: scan, report or validate
    #[command(subcommand)]
    // The chosen command - Purpose: What to do
    command: Command,
}

// Derive the subcommands - Purpose: The three commands
#[derive(Subcommand)]
// Define the commands - Purpose: The command line contract
enum Command {
    // Print findings - Purpose: The everyday command
    Scan(ScanArguments),
    // Write findings to a JSON file - Purpose: Keep a record
    Report {
        // Flatten the shared options - Purpose: Same as scan
        #[command(flatten)]
        // The shared options - Purpose: What to scan
        scan: ScanArguments,
        // Name the option with underscores - Purpose: Whole words
        #[arg(long = "report_file")]
        // Where to write - Purpose: Local or cloud
        report_file: String,
    },
    // Check a rule table - Purpose: Before using it
    Validate {
        // Name the option - Purpose: Required
        #[arg(long)]
        // The rule table location - Purpose: What to check
        rules: String,
    },
}

// Derive the word list - Purpose: Only these formats
#[derive(Clone, Copy, PartialEq, ValueEnum)]
// Define the output formats - Purpose: People or programs
enum OutputFormat {
    // Readable text - Purpose: Default
    Text,
    // JSON - Purpose: Programs
    Json,
}

// Derive the word list - Purpose: Only these levels
#[derive(Clone, Copy, PartialEq, PartialOrd, ValueEnum)]
// Define the log levels - Purpose: How much to say on the error stream
enum LogLevel {
    // Errors only - Purpose: Default
    Error,
    // Also warnings - Purpose: Unread files
    Warning,
    // Also a summary - Purpose: Counts
    Information,
    // Also details - Purpose: Settings
    Debug,
}

// Derive the options - Purpose: Shared by scan and report
#[derive(Args)]
// Define the shared options - Purpose: What and how to scan
struct ScanArguments {
    // Name the option - Purpose: Required
    #[arg(long)]
    // The project location - Purpose: What to scan
    path: String,
    // Name the option - Purpose: Required
    #[arg(long)]
    // The rule table location - Purpose: The rules
    rules: String,
    // Name the option - Purpose: Optional
    #[arg(long = "target_platform")]
    // The move target word - Purpose: Which hits count
    target_platform: Option<String>,
    // Name the option - Purpose: A switch
    #[arg(long = "include_comments")]
    // Match comments too - Purpose: Off by default
    include_comments: bool,
    // Name the option - Purpose: Choose the form
    #[arg(long = "output_format", value_enum, default_value_t = OutputFormat::Text)]
    // The output form - Purpose: Text or JSON
    output_format: OutputFormat,
    // Name the option - Purpose: Choose the noise
    #[arg(long = "log_level", value_enum, default_value_t = LogLevel::Error)]
    // The log level - Purpose: Error stream detail
    log_level: LogLevel,
}

// Define a function called command_line_load_rules - Purpose: Read and check the rule table through storage
fn command_line_load_rules(storage: &dyn StorageAdapter, location: &str) -> Outcome<RuleTable> {
    // Read the bytes - Purpose: A missing table is unreadable input
    let bytes = storage.read_bytes(location, STORAGE_FILE_SIZE_LIMIT).map_err(|error| error_model_unreadable(&format!("the rule table {location}: {}", error.message)))?;
    // Refuse an oversized table - Purpose: A configuration mistake
    if bytes.len() as u64 > STORAGE_FILE_SIZE_LIMIT {
        // Return the refusal - Purpose: Name the limit
        return Err(error_model_configuration("the rule table is over 5242880 bytes", Vec::new()));
    }
    // Check it - Purpose: Every error is listed
    rule_table_parse(&bytes)
}

// Define a function called command_line_scan - Purpose: Run one scan or report command
fn command_line_scan(storage: &dyn StorageAdapter, arguments: ScanArguments, report_file: Option<String>, output: &mut dyn Write, errors: &mut dyn Write) -> Outcome<i32> {
    // Read the target word - Purpose: An unknown word is a configuration error
    let target_platform = arguments.target_platform.as_deref().map(|name| rule_table_platform_from_name(name).ok_or_else(|| error_model_configuration("the target_platform must be google_cloud, amazon_web_services, microsoft_azure or open_source", Vec::new()))).transpose()?;
    // Refuse writing over the rule table or a scanned kind of file - Purpose: A report must not destroy an input
    if report_file.as_deref().is_some_and(|file| file == arguments.rules || crate::project::project_is_scanned_name(file)) {
        // Return the refusal - Purpose: Say why
        return Err(error_model_configuration("the report_file must not be the rule table or end like a project input file", Vec::new()));
    }
    // Load the rules - Purpose: Nothing is scanned with bad rules
    let table = command_line_load_rules(storage, &arguments.rules)?;
    // Log the settings on request - Purpose: Help find mistakes
    if arguments.log_level >= LogLevel::Debug {
        // Write the line - Purpose: Error stream only
        let _ = writeln!(errors, "debug: scanning {} with {} rules", arguments.path, table.rules.len());
    }
    // Scan - Purpose: The main work
    let report = project_scan_folder(storage, &ScanOptions { path: arguments.path, target_platform, include_comments: arguments.include_comments }, &table)?;
    // Log unread files on request - Purpose: Warnings go to the error stream
    if arguments.log_level >= LogLevel::Warning {
        // Write one line each - Purpose: Name them
        report.unreadable_files.iter().for_each(|unread| drop(writeln!(errors, "warning: {}: {}", unread.file, unread.reason)));
    }
    // Log the summary on request - Purpose: Counts
    if arguments.log_level >= LogLevel::Information {
        // Write the line - Purpose: Error stream only
        let _ = writeln!(errors, "information: {} files scanned, {} findings", report.files_scanned, report.findings.len());
    }
    // Write the file or print - Purpose: The two commands differ only here
    match report_file {
        // Report command - Purpose: Always JSON in the file
        Some(file) => {
            // Write it - Purpose: Through the same storage
            storage.write_bytes(&file, report_writer_json(&report).as_bytes())?;
            // Print a short confirmation - Purpose: Tell the verdict
            let _ = writeln!(output, "report written: verdict {}, {} findings, {} unreadable files", report.verdict, report.findings.len(), report.unreadable_files.len());
        }
        // Scan command - Purpose: Print in the chosen form
        None => {
            // Render - Purpose: Text or JSON
            let text = if arguments.output_format == OutputFormat::Json { report_writer_json(&report) } else { report_writer_text(&report) };
            // Print - Purpose: A closed pipe is not an internal failure
            let _ = output.write_all(text.as_bytes());
        }
    }
    // Choose the exit code - Purpose: Unreadable comes before findings
    Ok(if !report.unreadable_files.is_empty() { 3 } else if report.verdict == "fail" { 1 } else { 0 })
}

// Define a function called command_line_run - Purpose: Run a command against any storage and writers
pub fn command_line_run(arguments: &[String], storage: &dyn StorageAdapter, output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Add the program name that the parser expects
    let parsed = Cli::try_parse_from(std::iter::once("portability_lockin_scanner").chain(arguments.iter().map(String::as_str)));
    // Act on the parse - Purpose: Help and version are success, mistakes are configuration errors
    let result: Result<i32, ScanError> = match parsed {
        // Help or version - Purpose: Print and succeed
        Err(problem) if !problem.use_stderr() => {
            // Print the text - Purpose: Requested by the user
            let _ = write!(output, "{problem}");
            // Succeed - Purpose: Nothing went wrong
            Ok(0)
        }
        // A bad option - Purpose: Configuration error
        Err(problem) => Err(error_model_configuration("the command line is not acceptable", vec![problem.to_string()])),
        // A good command line - Purpose: Dispatch
        Ok(cli) => match cli.command {
            // Scan - Purpose: Print
            Command::Scan(scan) => command_line_scan(storage, scan, None, output, errors),
            // Report - Purpose: Write a file
            Command::Report { scan, report_file } => command_line_scan(storage, scan, Some(report_file), output, errors),
            // Validate - Purpose: Only check the table
            Command::Validate { rules } => command_line_load_rules(storage, &rules).map(|table| {
                // Confirm - Purpose: Name version, date and size
                let _ = writeln!(output, "rule table {} dated {} is valid: {} rules", table.rule_table_version, table.rule_table_date, table.rules.len());
                // Succeed - Purpose: Valid
                0
            }),
        },
    };
    // Turn an error into its response and code - Purpose: One error path
    result.unwrap_or_else(|error| {
        // Write the response - Purpose: Programs read it
        let _ = writeln!(errors, "{}", error_model_response(&error));
        // Return its code - Purpose: Documented table
        error_model_exit_code(error.kind)
    })
}

// Define a function called command_line_main - Purpose: Run with the real storage and streams
pub fn command_line_main(arguments: &[String]) -> i32 {
    // Choose the storage for this build - Purpose: Cloud addresses need the feature
    #[cfg(feature = "cloud_storage")]
    // Build the routing storage - Purpose: Local and cloud
    let storage = crate::cloud_storage::CloudStorage::new(Box::new(crate::cloud_storage::EnvironmentStoreFactory));
    // Choose the storage for the default build - Purpose: Local only
    #[cfg(not(feature = "cloud_storage"))]
    // Build the local storage - Purpose: Refuse cloud addresses plainly
    let storage = LocalOnly;
    // Run - Purpose: Standard streams
    command_line_run(arguments, &storage, &mut std::io::stdout(), &mut std::io::stderr())
}

// Build the next item only without cloud storage - Purpose: The default build
#[cfg(not(feature = "cloud_storage"))]
// Define the local only storage - Purpose: Say plainly that cloud support is not built in
pub struct LocalOnly;

// Build the next item only without cloud storage - Purpose: The default build
#[cfg(not(feature = "cloud_storage"))]
// Implement it - Purpose: Check the address then delegate
impl StorageAdapter for LocalOnly {
    // List - Purpose: Local only
    fn list_files(&self, root: &str) -> Outcome<Vec<crate::storage_adapter::Entry>> {
        // Check then list - Purpose: Refuse cloud addresses
        crate::storage_adapter::LocalStorage.list_files(&command_line_local_path(root)?)
    }
    // Read - Purpose: Local only
    fn read_bytes(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Check then read - Purpose: Refuse cloud addresses
        crate::storage_adapter::LocalStorage.read_bytes(&command_line_local_path(address)?, limit)
    }
    // Write - Purpose: Local only
    fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Check then write - Purpose: Refuse cloud addresses
        crate::storage_adapter::LocalStorage.write_bytes(&command_line_local_path(address)?, bytes)
    }
}

// Build the next item only without cloud storage - Purpose: The default build
#[cfg(not(feature = "cloud_storage"))]
// Define a function called command_line_local_path - Purpose: Pass local paths and refuse cloud ones
fn command_line_local_path(address: &str) -> Outcome<String> {
    // Parse the address - Purpose: Find the platform
    let location = crate::location::location_parse(address)?;
    // Refuse a cloud address - Purpose: Name the features
    if location.platform != crate::location::LocationPlatform::Local {
        // Return the refusal - Purpose: Say how to get support
        return Err(error_model_unreadable("cloud addresses need a build with the feature google_cloud, amazon_web_services or microsoft_azure"));
    }
    // Return the path - Purpose: Unchanged
    Ok(location.path)
}

// Define a function called command_line_internal_error - Purpose: Report an unexpected failure
pub fn command_line_internal_error() -> i32 {
    // Write the response - Purpose: Same shape as other errors
    eprintln!("{}", error_model_response(&ScanError { kind: ErrorKind::Internal, message: "an unexpected internal failure".to_string(), details: Vec::new() }));
    // Return four - Purpose: Documented code
    error_model_exit_code(ErrorKind::Internal)
}
