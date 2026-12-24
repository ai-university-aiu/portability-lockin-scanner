// Build these tests only with cloud storage - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Allow unused helpers - Purpose: A single platform feature uses only some of them
#![allow(dead_code)]
// Include the shared helpers - Purpose: One way to run commands
mod common;
// Import the helpers - Purpose: Run and find inputs
use common::{common_inputs, common_run};
// Import the adapter and factory seam - Purpose: Point it at emulators
use portability_lockin_scanner::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the outcome type - Purpose: The factory returns it
use portability_lockin_scanner::error_model::Outcome;
// Import the location type - Purpose: The factory receives it
use portability_lockin_scanner::location::ParsedLocation;
// Import the local adapter and interface - Purpose: Reference answers
use portability_lockin_scanner::storage_adapter::{LocalStorage, StorageAdapter};
// Import the store trait - Purpose: What emulator builders produce
use object_store::ObjectStore;
// Import Arc - Purpose: Share stores
use std::sync::Arc;

// Define how a store is opened - Purpose: One function per emulator
type Opener = fn(&str) -> Outcome<Arc<dyn ObjectStore>>;

// Define the emulator factory - Purpose: Never a real endpoint
struct EmulatorFactory(Opener);

// Implement the factory - Purpose: Open the emulator store
impl CloudStoreFactory for EmulatorFactory {
    // Open a store - Purpose: By container name
    fn open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Delegate - Purpose: The platform builder
        (self.0)(&location.container)
    }
}

// Define a function called emulator_ready - Purpose: Skip with a printed note unless asked and answering
fn emulator_ready(name: &str, port: u16) -> bool {
    // Require the switch - Purpose: A plain cargo test uses no network
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") {
        // Say so - Purpose: Never silent
        println!("SKIPPED {name}: set EMULATOR_TESTS=1");
        // Skip - Purpose: Done
        return false;
    }
    // When asked, a silent emulator is a failure - Purpose: A skipped path must never look tested
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "the {name} emulator does not answer on port {port}");
    // Run the test - Purpose: Emulator answers
    true
}

// Define a function called emulator_http - Purpose: Prepare buckets with the curl program
fn emulator_http(method: &str, url: &str, headers: &[String], body: &[u8]) -> (u16, Vec<u8>) {
    // Import the writer - Purpose: Send the body on standard input
    use std::io::Write;
    // Build the arguments - Purpose: Quiet, bounded, printing the status last
    let mut arguments: Vec<String> = ["-s", "-m", "60", "-w", "\n%{http_code}", "-X", method].map(String::from).to_vec();
    // Add the headers - Purpose: As given
    headers.iter().for_each(|header| arguments.extend(["-H".to_string(), header.clone()]));
    // Add the body and address - Purpose: Binary safe
    arguments.extend(["--data-binary".to_string(), "@-".to_string(), url.to_string()]);
    // Start curl - Purpose: Required for these tests only
    let mut child = std::process::Command::new("curl").args(&arguments).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().expect("curl is needed");
    // Send the body - Purpose: Then close
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Read the answer - Purpose: Body then status
    let answer = child.wait_with_output().unwrap().stdout;
    // Find the status line - Purpose: The last line
    let split = answer.iter().rposition(|byte| *byte == b'\n').unwrap_or(0);
    // Return status and body - Purpose: Done
    (String::from_utf8_lossy(&answer[split..]).trim().parse().unwrap_or(0), answer[..split].to_vec())
}

// Define a function called bucket_name - Purpose: Unique to this tool and this run
fn bucket_name(part: &str) -> String {
    // Join the tool, the part and the process number - Purpose: Seven builds share the emulators
    format!("portability-lockin-scanner-{part}-{}", std::process::id())
}

// Define a function called project_files - Purpose: The example project and rules with their names
fn project_files() -> Vec<(String, Vec<u8>)> {
    // List the example project - Purpose: Real files
    let mut files: Vec<(String, Vec<u8>)> = LocalStorage.list_files(&format!("{}/example_project", common_inputs())).unwrap().iter().map(|entry| (format!("example_project/{}", entry.relative), std::fs::read(&entry.address).unwrap())).collect();
    // Add the rules - Purpose: Read from the cloud too
    files.push(("rules.json".to_string(), include_bytes!("../rules/rules.json").to_vec()));
    // Return them - Purpose: Done
    files
}

// Define a function called remove_objects - Purpose: Leave the shared emulators as they were found
fn remove_objects(open: Opener, container: &str) {
    // Import the stream helpers - Purpose: List then delete
    use futures::TryStreamExt;
    // Import the delete call - Purpose: One object at a time
    use object_store::ObjectStoreExt;
    // Open the store - Purpose: Same emulator
    let store = open(container).unwrap();
    // Run the listing and deletions - Purpose: Every object this test made
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        // List everything - Purpose: In this container only
        let found: Vec<_> = store.list(None).try_collect().await.unwrap();
        // Loop over the objects - Purpose: Delete each
        for object in found {
            // Delete it - Purpose: Clean up
            store.delete(&object.location).await.unwrap();
        }
    });
}

// Define a function called scan_matches_local - Purpose: The cloud answer must equal the local answer byte for byte
fn scan_matches_local(storage: &CloudStorage, prefix: &str) {
    // Scan the cloud copy - Purpose: JSON
    let cloud = common_run(storage, &["scan", "--path", &format!("{prefix}/example_project"), "--rules", &format!("{prefix}/rules.json"), "--output_format", "json"]);
    // Scan the local copy - Purpose: Reference
    let local = common_run(&LocalStorage, &["scan", "--path", &format!("{}/example_project", common_inputs()), "--rules", &format!("{}/rules.json", common_inputs()), "--output_format", "json"]);
    // Compare - Purpose: Identical
    assert_eq!((cloud.0, &cloud.1), (local.0, &local.1), "{}", cloud.2);
    // Require real findings - Purpose: Two empty answers must not pass
    assert!(cloud.0 == 1 && cloud.1.contains("bigquery_machine_learning_create_model"));
}

// Build the next test only for Amazon - Purpose: Needs the adapter
#[cfg(feature = "amazon_web_services")]
// Mark a test - Purpose: Run by cargo
#[test]
// Check the Amazon adapter against moto - Purpose: List, read and write
fn test_amazon_web_services_emulator() {
    // Skip unless asked - Purpose: No network by default
    if !emulator_ready("moto", 5001) { return; }
    // Make the bucket - Purpose: Unique name
    let bucket = bucket_name("amazon");
    // Create it - Purpose: Plain request is accepted by the emulator
    assert_eq!(emulator_http("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[], b"").0, 200);
    // Open with dummy credentials - Purpose: Local only
    let open: Opener = |name| portability_lockin_scanner::platform_amazon_web_services::platform_amazon_web_services_open_store_from_builder(object_store::aws::AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("dummy").with_secret_access_key("dummy"), name);
    // Build the adapter - Purpose: Over the emulator
    let storage = CloudStorage::new(Box::new(EmulatorFactory(open)));
    // Upload through the adapter - Purpose: Tests writing
    project_files().iter().for_each(|(path, bytes)| storage.write_bytes(&format!("s3://{bucket}/{path}"), bytes).unwrap());
    // Compare - Purpose: Tests listing and reading
    scan_matches_local(&storage, &format!("s3://{bucket}"));
    // Write a report and read it back - Purpose: The report command
    assert_eq!(common_run(&storage, &["report", "--path", &format!("s3://{bucket}/example_project"), "--rules", &format!("s3://{bucket}/rules.json"), "--report_file", &format!("s3://{bucket}/report.json")]).0, 1);
    // Check the content - Purpose: It arrived
    assert!(String::from_utf8(storage.read_bytes(&format!("s3://{bucket}/report.json"), 1_000_000).unwrap()).unwrap().contains("\"verdict\": \"fail\""));
    // Remove the objects - Purpose: Clean up
    remove_objects(open, &bucket);
    // Remove the bucket - Purpose: Clean up
    assert_eq!(emulator_http("DELETE", &format!("http://127.0.0.1:5001/{bucket}"), &[], b"").0, 204);
}

// Build the next item only for Google - Purpose: Needs the adapter
#[cfg(feature = "google_cloud")]
// Define a function called google_store - Purpose: Point at a local look-alike
fn google_store(host: &str, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build with the emulator settings - Purpose: No real credential
    portability_lockin_scanner::platform_google_cloud::platform_google_cloud_open_store_from_builder(portability_lockin_scanner::platform_google_cloud::platform_google_cloud_apply_emulator(object_store::gcp::GoogleCloudStorageBuilder::new(), host), bucket)
}

// Build the next item only for Google - Purpose: Needs the adapter
#[cfg(feature = "google_cloud")]
// Define a function called google_seed - Purpose: Create a bucket and upload through the JSON interface
fn google_seed(host: &str, bucket: &str) {
    // Create the bucket - Purpose: Unique name
    assert_eq!(emulator_http("POST", &format!("http://{host}/storage/v1/b"), &["content-type: application/json".to_string()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()).0, 200);
    // Upload each file - Purpose: These emulators refuse or half accept the adapter's upload
    project_files().iter().for_each(|(path, bytes)| assert_eq!(emulator_http("POST", &format!("http://{host}/upload/storage/v1/b/{bucket}/o?uploadType=media&name={}", path.replace('/', "%2F")), &["content-type: application/octet-stream".to_string()], bytes).0, 200));
}

// Build the next item only for Google - Purpose: Needs the emulator
#[cfg(feature = "google_cloud")]
// Define a function called google_remove - Purpose: Delete the seeded objects and bucket through the JSON interface
fn google_remove(host: &str, bucket: &str) {
    // Loop over the seeded names and the report - Purpose: Delete each
    for path in project_files().iter().map(|(path, _)| path.clone()).chain(["report.json".to_string()]) {
        // Delete it, whether or not it exists - Purpose: Clean up
        emulator_http("DELETE", &format!("http://{host}/storage/v1/b/{bucket}/o/{}", path.replace('/', "%2F")), &[], b"");
    }
    // Delete the bucket - Purpose: Clean up
    emulator_http("DELETE", &format!("http://{host}/storage/v1/b/{bucket}"), &[], b"");
}

// Build the next test only for Google - Purpose: Needs the adapter
#[cfg(feature = "google_cloud")]
// Mark a test - Purpose: Run by cargo
#[test]
// Check the Google adapter against fake-gcs-server - Purpose: List and read; the write is refused there
fn test_google_cloud_emulator() {
    // Skip unless asked - Purpose: No network by default
    if !emulator_ready("fake-gcs-server", 4443) { return; }
    // Seed a unique bucket - Purpose: Through the JSON interface
    let bucket = bucket_name("google");
    // Upload - Purpose: Prepare
    google_seed("127.0.0.1:4443", &bucket);
    // Open the adapter - Purpose: Emulator only
    let storage = CloudStorage::new(Box::new(EmulatorFactory(|name| google_store("127.0.0.1:4443", name))));
    // Compare - Purpose: Tests listing and reading
    scan_matches_local(&storage, &format!("gs://{bucket}"));
    // Writing is refused by this emulator - Purpose: Recorded limit, never counted as tested
    assert!(storage.write_bytes(&format!("gs://{bucket}/report.json"), b"{}").is_err());
    // Clean up - Purpose: Shared emulator
    google_remove("127.0.0.1:4443", &bucket);
}

// Build the next test only for Google - Purpose: Needs the adapter
#[cfg(feature = "google_cloud")]
// Mark a test - Purpose: Run by cargo
#[test]
// Check the Google write against storage-testbench - Purpose: The bytes must arrive
fn test_google_cloud_testbench_write() {
    // Skip unless asked - Purpose: No network by default
    if !emulator_ready("storage-testbench", 9000) { return; }
    // Seed a unique bucket - Purpose: Through the JSON interface
    let bucket = bucket_name("testbench");
    // Upload - Purpose: Prepare
    google_seed("127.0.0.1:9000", &bucket);
    // Open the adapter - Purpose: Emulator only
    let storage = CloudStorage::new(Box::new(EmulatorFactory(|name| google_store("127.0.0.1:9000", name))));
    // Write; the emulator's answer lacks a header so the client reports an error - Purpose: Only the arrival is checked
    let outcome = storage.write_bytes(&format!("gs://{bucket}/report.json"), b"{\"written\":true}");
    // Read back through the JSON interface, not the adapter - Purpose: Independent proof
    let stored = emulator_http("GET", &format!("http://127.0.0.1:9000/storage/v1/b/{bucket}/o/report.json?alt=media"), &[], b"").1;
    // Check arrival and show the client answer - Purpose: Honest record
    assert_eq!(stored, b"{\"written\":true}");
    // Print the client result - Purpose: Seen with nocapture
    println!("testbench adapter write reported success: {}", outcome.is_ok());
    // Clean up - Purpose: Shared emulator
    google_remove("127.0.0.1:9000", &bucket);
}

// Build the next item only for Azure - Purpose: Needs the adapter
#[cfg(feature = "microsoft_azure")]
// Define a function called azure_container_call - Purpose: Create or delete a container, signed with the public development key of Azurite
fn azure_container_call(method: &str, container: &str) -> u16 {
    // The signing program - Purpose: A small standard library script avoids extra crates
    let script = "import base64,hashlib,hmac,sys,email.utils\nd=email.utils.formatdate(usegmt=True)\nk=base64.b64decode('Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==')\nt=sys.argv[2]+chr(10)*12+'x-ms-date:'+d+chr(10)+'x-ms-version:2021-08-06'+chr(10)+'/devstoreaccount1/devstoreaccount1/'+sys.argv[1]+chr(10)+'restype:container'\nprint(d)\nprint(base64.b64encode(hmac.new(k,t.encode(),hashlib.sha256).digest()).decode())";
    // Run it - Purpose: Get date and signature
    let output = std::process::Command::new("python3").args(["-I", "-c", script, container, method]).output().expect("python3 is needed");
    // Split the two lines - Purpose: Date then signature
    let text = String::from_utf8(output.stdout).unwrap();
    // Take them - Purpose: In order
    let mut lines = text.lines();
    // Build the headers - Purpose: Shared key form
    let headers = [format!("x-ms-date: {}", lines.next().unwrap()), "x-ms-version: 2021-08-06".to_string(), "Content-Type:".to_string(), format!("Authorization: SharedKey devstoreaccount1:{}", lines.next().unwrap())];
    // Send the call - Purpose: Return the status
    emulator_http(method, &format!("http://127.0.0.1:10000/devstoreaccount1/{container}?restype=container"), &headers, b"").0
}

// Build the next test only for Azure - Purpose: Needs the adapter
#[cfg(feature = "microsoft_azure")]
// Mark a test - Purpose: Run by cargo
#[test]
// Check the Azure adapter against Azurite - Purpose: List, read and write through its blob endpoint
fn test_microsoft_azure_emulator() {
    // Skip unless asked - Purpose: No network by default
    if !emulator_ready("Azurite", 10000) { return; }
    // Make the container - Purpose: Unique name
    let container = bucket_name("azure");
    // Create it - Purpose: Signed request
    assert_eq!(azure_container_call("PUT", &container), 201);
    // Open with the emulator switch - Purpose: Local development account only
    let open: Opener = |name| portability_lockin_scanner::platform_microsoft_azure::platform_microsoft_azure_open_store_from_builder(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true), name, "");
    // Build the adapter - Purpose: Over the emulator
    let storage = CloudStorage::new(Box::new(EmulatorFactory(open)));
    // Upload through the adapter - Purpose: Tests writing
    project_files().iter().for_each(|(path, bytes)| storage.write_bytes(&format!("abfss://{container}/{path}"), bytes).unwrap());
    // Compare - Purpose: Tests listing and reading
    scan_matches_local(&storage, &format!("abfss://{container}"));
    // Remove the container and its objects - Purpose: Clean up
    assert_eq!(azure_container_call("DELETE", &container), 202);
}
