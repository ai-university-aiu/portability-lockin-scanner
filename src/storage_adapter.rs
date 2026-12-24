// Import the error helpers - Purpose: Report unreadable places
use crate::error_model::{error_model_unreadable, Outcome};
// Import the reader trait - Purpose: Bounded reads
use std::io::Read;
// Import the path type - Purpose: Walk folders
use std::path::Path;

// Set the largest file - Purpose: Guard memory
pub const STORAGE_FILE_SIZE_LIMIT: u64 = 5_242_880;
// Set the deepest folder - Purpose: Guard the walk
pub const STORAGE_FOLDER_DEPTH_LIMIT: usize = 32;
// Set the most files - Purpose: Guard time and memory
pub const STORAGE_FILE_COUNT_LIMIT: usize = 100_000;

// Derive common behaviors - Purpose: Entries are built by mocks
#[derive(Debug, Clone)]
// Define one listed thing - Purpose: A file to read or a problem to name
pub struct Entry {
    // The path relative to the root with forward slashes - Purpose: The same on every platform
    pub relative: String,
    // The address to read - Purpose: Given back to the adapter
    pub address: String,
    // A reason it cannot be read, if any - Purpose: Never skip silently
    pub problem: Option<String>,
}

// Define the storage interface - Purpose: One seam for every platform and for tests
pub trait StorageAdapter {
    // List the files under a root - Purpose: Find the work
    fn list_files(&self, root: &str) -> Outcome<Vec<Entry>>;
    // Read at most about the limit plus one byte - Purpose: The caller can tell that a file is too large
    fn read_bytes(&self, address: &str, limit: u64) -> Outcome<Vec<u8>>;
    // Write a whole file - Purpose: Save a report
    fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the local adapter - Purpose: The open source path with no network
pub struct LocalStorage;

// Implement the local adapter - Purpose: Ordinary files
impl StorageAdapter for LocalStorage {
    // List a folder or a single file - Purpose: Both are allowed as the root
    fn list_files(&self, root: &str) -> Outcome<Vec<Entry>> {
        // Read what the root is - Purpose: A missing root is unreadable
        let kind = std::fs::metadata(root).map_err(|error| error_model_unreadable(&format!("the path {root} cannot be read: {}", error.kind())))?;
        // Handle a single file - Purpose: Scan just it
        if kind.is_file() {
            // Return one entry - Purpose: Named by its final name
            return Ok(vec![Entry { relative: crate::location::location_final_name(root), address: root.to_string(), problem: None }]);
        }
        // Refuse special things - Purpose: A pipe or device could block forever
        if !kind.is_dir() {
            // Return the refusal - Purpose: Say why
            return Err(error_model_unreadable(&format!("the path {root} is neither a file nor a folder")));
        }
        // Start the list - Purpose: Collect
        let mut entries = Vec::new();
        // Walk the folder - Purpose: Depth starts at zero
        storage_adapter_walk(Path::new(root), "", 0, &mut entries);
        // Return the list - Purpose: Finished
        Ok(entries)
    }
    // Read a bounded file - Purpose: A file may grow after listing
    fn read_bytes(&self, address: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Describe a failure without file content - Purpose: Safe messages
        let fail = |error: std::io::Error| error_model_unreadable(&format!("cannot be read: {}", error.kind()));
        // Refuse anything that is not a regular file - Purpose: A pipe could block forever
        if !std::fs::metadata(address).map_err(fail)?.is_file() {
            // Return the refusal - Purpose: Say why
            return Err(error_model_unreadable("is not a regular file"));
        }
        // Start the buffer - Purpose: Collect
        let mut bytes = Vec::new();
        // Read up to one byte past the limit - Purpose: Detect oversize without loading it all
        std::fs::File::open(address).map_err(fail)?.take(limit + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Return the bytes - Purpose: The caller checks the size
        Ok(bytes)
    }
    // Write a report file - Purpose: Plain overwrite of the named file
    fn write_bytes(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Write or explain - Purpose: A bad output path is an input problem
        std::fs::write(address, bytes).map_err(|error| error_model_unreadable(&format!("the file {address} cannot be written: {}", error.kind())))
    }
}

// Define a function called storage_adapter_walk - Purpose: Visit a folder in name order without following links
fn storage_adapter_walk(folder: &Path, prefix: &str, depth: usize, entries: &mut Vec<Entry>) {
    // Name a problem at this place - Purpose: Every unread place is listed
    let problem = |relative: String, reason: &str| Entry { relative, address: String::new(), problem: Some(reason.to_string()) };
    // Read the folder - Purpose: An unreadable folder is named
    let Ok(listing) = std::fs::read_dir(folder) else {
        // Record it - Purpose: Never skip silently
        entries.push(problem(if prefix.is_empty() { ".".to_string() } else { prefix.to_string() }, "the folder cannot be read"));
        // Continue elsewhere - Purpose: Finish the rest
        return;
    };
    // Collect the children - Purpose: Sort them before visiting
    let mut children: Vec<_> = listing.filter_map(Result::ok).collect();
    // Sort by name - Purpose: The same order everywhere
    children.sort_by_key(|child| child.file_name());
    // Loop over the children - Purpose: Files, folders and links
    for child in children {
        // Stop past the count limit - Purpose: Guard time and memory
        if entries.len() > STORAGE_FILE_COUNT_LIMIT {
            // Leave the loop - Purpose: The project module names the refusal
            break;
        }
        // Take the name - Purpose: Paths in reports
        let name = child.file_name();
        // Join the relative path - Purpose: Forward slashes everywhere
        let relative = format!("{prefix}{}", name.to_string_lossy());
        // Read the type without following links - Purpose: A link is seen as a link
        let Ok(kind) = child.file_type() else {
            // Record it - Purpose: Never skip silently
            entries.push(problem(relative, "the entry cannot be read"));
            // Next child - Purpose: Continue
            continue;
        };
        // Choose by type - Purpose: Links, folders and files
        if kind.is_symlink() {
            // Record only links to folders or scannable names - Purpose: Other links hold nothing to scan
            if crate::project::project_is_scanned_name(&relative) || std::fs::metadata(child.path()).is_ok_and(|target| target.is_dir()) {
                // Record it - Purpose: Never skip silently
                entries.push(problem(relative, "a symbolic link, which is not followed"));
            }
        // Otherwise test for a folder - Purpose: Folders are walked
        } else if kind.is_dir() {
            // Skip the version control folder - Purpose: It holds history, not project files
            if name != ".git" {
                // Refuse a folder that is too deep - Purpose: Guard the walk
                if depth + 1 > STORAGE_FOLDER_DEPTH_LIMIT {
                    // Record it - Purpose: Named, not scanned
                    entries.push(problem(relative, "the folder is deeper than 32 levels"));
                } else {
                    // Visit it - Purpose: Recurse
                    storage_adapter_walk(&child.path(), &format!("{relative}/"), depth + 1, entries);
                }
            }
        // Otherwise test for an input file - Purpose: Only those are listed
        } else if crate::project::project_is_scanned_name(&relative) {
            // Keep a file that a reader understands, refusing unusual names - Purpose: The address must round-trip
            match child.path().to_str() {
                // Usable address - Purpose: Keep it
                Some(address) => entries.push(Entry { relative, address: address.to_string(), problem: None }),
                // Unusable address - Purpose: Never skip silently
                None => entries.push(problem(relative, "the file name is not valid UTF-8")),
            }
        }
    }
}
