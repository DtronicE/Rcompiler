use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TestProject {
    directory: PathBuf,
}

impl TestProject {
    fn new() -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

        let directory = std::env::temp_dir().join(format!(
            "sema_diagnostics_test_{}_{}",
            std::process::id(),
            id
        ));

        fs::create_dir_all(&directory).expect("Test directory should be created");

        Self { directory }
    }

    fn write_file(&self, filename: &str, contents: &str) -> PathBuf {
        let path = self.directory.join(filename);

        fs::write(&path, contents).expect("Test source file should be written");

        path
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn run_diagnostics(arguments: &[&str], project: &TestProject) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sema-diagnostics"))
        .args(arguments)
        .current_dir(&project.directory)
        .output()
        .expect("Diagnostics CLI should execute")
}

fn parse_response(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("CLI should produce valid JSON")
}

// Argument validation tests.

#[test]
fn diagnostics_cli_reports_missing_argument() {
    let project = TestProject::new();

    let output = run_diagnostics(&[], &project);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["code"], "CLI001");
    assert_eq!(response["diagnostics"][0]["severity"], "error");
}

#[test]
fn diagnostics_cli_rejects_too_many_arguments() {
    let project = TestProject::new();

    let output = run_diagnostics(&["program.sm", "extra.sm"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["code"], "CLI002");
}

#[test]
fn diagnostics_cli_rejects_invalid_extension() {
    let project = TestProject::new();

    project.write_file("program.txt", "show(10)");

    let output = run_diagnostics(&["program.txt"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["code"], "CLI003");
}

// Compilation diagnostics tests.

#[test]
fn diagnostics_cli_reports_semantic_errors_as_json() {
    let project = TestProject::new();

    project.write_file("invalid.sm", "show(undefined_variable)");

    let output = run_diagnostics(&["invalid.sm"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);

    let diagnostics = response["diagnostics"]
        .as_array()
        .expect("Diagnostics should be a JSON array");

    assert!(!diagnostics.is_empty());

    let diagnostic = &diagnostics[0];

    assert!(diagnostic["code"].is_string());
    assert!(diagnostic["category"].is_string());
    assert_eq!(diagnostic["severity"], "error");
    assert!(diagnostic["message"].is_string());
    assert!(diagnostic["suggestion"].is_string());
    assert!(diagnostic["location"].is_object());
    assert!(diagnostic["sourceLine"].is_string());
}

#[test]
fn diagnostics_cli_reports_lexical_errors_as_json() {
    let project = TestProject::new();

    project.write_file("invalid.sm", "show(@)");

    let output = run_diagnostics(&["invalid.sm"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["severity"], "error");
    assert!(response["diagnostics"][0]["location"].is_object());
}

#[test]
fn diagnostics_cli_reports_syntax_errors_as_json() {
    let project = TestProject::new();

    project.write_file("invalid.sm", "show(");

    let output = run_diagnostics(&["invalid.sm"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["severity"], "error");
    assert!(response["diagnostics"][0]["location"].is_object());
}

#[test]
fn diagnostics_cli_reports_module_errors_as_json() {
    let project = TestProject::new();

    project.write_file("invalid.sm", "import missing_module");

    let output = run_diagnostics(&["invalid.sm"], &project);

    assert!(!output.status.success());

    let response = parse_response(&output);

    assert_eq!(response["success"], false);
    assert_eq!(response["diagnostics"][0]["code"], "MOD001");
    assert_eq!(response["diagnostics"][0]["category"], "MODULE");
    assert_eq!(response["diagnostics"][0]["severity"], "error");
    assert!(response["diagnostics"][0]["location"].is_null());
}

// Successful compilation test.

#[test]
fn diagnostics_cli_returns_empty_diagnostics_for_valid_source() {
    let project = TestProject::new();

    project.write_file("valid.sm", r#"show("Hello from diagnostics CLI!")"#);

    let output = run_diagnostics(&["valid.sm"], &project);

    assert!(
        output.status.success(),
        "Compilation failed: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    let response = parse_response(&output);

    assert_eq!(response["success"], true);
    assert_eq!(response["diagnostics"].as_array().unwrap().len(), 0);
}
