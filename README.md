<h1 align="center">Portability Lock-in Scanner</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-green?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Lists the vendor-only constructs in machine learning training SQL, pipeline files, notebooks, and Python code, before a move finds them the hard way.</strong></p>

---

## What it does

`portability_lockin_scanner` reads `.sql`, `.yaml`, `.yml`, `.ipynb`, and `.py` files as data (nothing is executed), matches them against an editable rule table, and prints each hit with its file, line, vendor, severity, and a plain sentence on what leaving it requires. A blocker makes it exit with 1, so it can gate a build. It uses no machine learning and no network for a local scan.

**It only looks for the constructs listed in the rule table.** A clean result does not prove that a project is portable.

## Build and use

```
cargo build --release
cargo test

target/release/portability_lockin_scanner scan --path conformance/inputs/example_project --rules rules/rules.json
target/release/portability_lockin_scanner scan --path conformance/inputs/example_project --rules rules/rules.json --target_platform microsoft_azure
target/release/portability_lockin_scanner report --path conformance/inputs/example_project --rules rules/rules.json --report_file lockin.json
target/release/portability_lockin_scanner validate --rules rules/rules.json
```

Options of `scan` and `report`: `--target_platform` (`google_cloud`, `amazon_web_services`, `microsoft_azure` or `azure`, `open_source`), `--include_comments`, `--output_format` (`text`, `json`), `--log_level`.

| Exit code | Meaning |
|---|---|
| 0 | no blocker (or, for `validate`, a valid rule table) |
| 1 | at least one blocker |
| 2 | configuration or schema error |
| 3 | unreadable input: a file that cannot be read or parsed is named and the rest is still scanned |
| 4 | internal error |

## The rule table

[rules/rules.json](rules/rules.json) holds 20 starter rules for Google Cloud, Amazon Web Services, and Microsoft Azure. 19 name a page read on 2026-12-24; one has no evidence address and is reported as unverified. Adding a construct needs no change to the program; [schemas](schemas) describes the format.

A note on BigQuery ML: a model with a `TRANSFORM` clause **can** be exported, with restrictions (listed input types and functions only, not when the training data had ARRAY, TIMESTAMP, or GEOGRAPHY features, and preprocessing written outside the clause is not in the model). The rule is a warning that says so.

## Status

Version 0.1.0 is built and tested on one Linux machine. `cargo test` runs 32 tests and all pass; `EMULATOR_TESTS=1 cargo test --all-features` runs 36 and all pass; the Python wrapper has 3 tests, which pass. Windows and macOS are untested. No release or tag exists.

**Not built:** libraries for Java, JavaScript or TypeScript, Go, and C#; SARIF output; code conversion; packaging of the Python wrapper. **Not scanned:** SQL inside Python strings, JSON pipeline definitions, and templates that are not valid YAML. The full list of limits is in [Completion](docs/6_Completion_v2.txt).

## Cloud storage (optional, tested against emulators only)

The default build is local only. Features `google_cloud`, `amazon_web_services`, and `microsoft_azure` add `gs://`, `s3://`, and `abfss://` locations for the project, the rule table, and the report, using each platform's standard credential search.

| Feature | Emulator used | Result |
|---|---|---|
| `amazon_web_services` | moto | list, read, write tested |
| `microsoft_azure` | Azurite (blob endpoint; it has no data lake endpoint) | list, read, write tested |
| `google_cloud` | fake-gcs-server | list and read tested; it refused the write |
| `google_cloud` | storage-testbench | written bytes arrived, but the client reported failure |

No adapter was run against a real cloud. `STORAGE_EMULATOR_HOST` is for local emulators only: when set, the Google adapter skips the real credential search and allows plain http.

```
cargo build --release --all-features
EMULATOR_TESTS=1 cargo test --all-features   # emulators on 127.0.0.1 ports 5001, 4443, 10000, 9000; needs curl and python3
```

## Python

```
cargo build
python3 libraries/python/tests/test_wrapper.py
```

`libraries/python/portability_lockin_scanner` only runs the program and returns its report. Set `PORTABILITY_LOCKIN_SCANNER_PROGRAM` to the program's path.

## Documents

[Definition](docs/1_Definition_v2.txt), [Specification](docs/2_Specification_v2.txt), [Pseudocode](docs/3_Pseudocode_v2.txt), [Architecture](docs/4_Architecture_v2.txt), [Refinement](docs/5_Refinement_v2.txt), [Completion](docs/6_Completion_v2.txt), [Demonstration](docs/7_Demonstration_v2.txt), [announcing paper](paper/portability_lockin_scanner_paper_v1.txt), [constitution](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
