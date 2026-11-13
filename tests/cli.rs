use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TestProject {
    directory: PathBuf,
}

impl TestProject {
    fn new() -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

        let directory =
            std::env::temp_dir().join(format!("sema_cli_test_{}_{}", std::process::id(), id));

        fs::create_dir_all(&directory).expect("Test project directory should be created");

        Self { directory }
    }

    fn path(&self, filename: &str) -> PathBuf {
        self.directory.join(filename)
    }

    fn write_file(&self, filename: &str, contents: &str) -> PathBuf {
        let path = self.path(filename);

        fs::write(&path, contents).expect("Test file should be written");

        path
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn run_cli(arguments: &[&str], working_directory: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sema"))
        .args(arguments)
        .current_dir(working_directory)
        .output()
        .expect("SEMA CLI should execute")
}

// Basic CLI behavior tests.

#[test]
fn cli_displays_help_successfully() {
    let project = TestProject::new();

    let output = run_cli(&["help"], &project.directory);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("SEMA"));
    assert!(stdout.contains("sema run"));
    assert!(stdout.contains("sema check"));
    assert!(stdout.contains("sema build"));
}

#[test]
fn cli_rejects_unknown_commands() {
    let project = TestProject::new();

    let output = run_cli(&["unknown", "program.sm"], &project.directory);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("Unknown command"));
}

// Run command tests.

#[test]
fn cli_runs_valid_source_program() {
    let project = TestProject::new();

    project.write_file(
        "hello.sm",
        r#"
            show("Hello from the SEMA CLI!")
        "#,
    );

    let output = run_cli(&["run", "hello.sm"], &project.directory);

    assert!(
        output.status.success(),
        "CLI execution failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("Hello from the SEMA CLI!"));
    assert!(stdout.contains("EXECUTION COMPLETED"));
}

#[test]
fn cli_reports_missing_files() {
    let project = TestProject::new();

    let output = run_cli(&["run", "missing.sm"], &project.directory);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("does not exist"));
}

#[test]
fn cli_rejects_invalid_file_extensions() {
    let project = TestProject::new();

    project.write_file("program.txt", "show(10)");

    let output = run_cli(&["run", "program.txt"], &project.directory);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("Invalid program file"));
}

// Check command tests.

#[test]
fn cli_checks_valid_source_program() {
    let project = TestProject::new();

    project.write_file(
        "valid.sm",
        r#"
            set(score, 100)
            show(score)
        "#,
    );

    let output = run_cli(&["check", "valid.sm"], &project.directory);

    assert!(
        output.status.success(),
        "CLI check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("Sema check successful"));
    assert!(stdout.contains("No compilation errors found"));
}

#[test]
fn cli_rejects_invalid_source_programs() {
    let project = TestProject::new();

    project.write_file(
        "invalid.sm",
        r#"
            show(undefined_variable)
        "#,
    );

    let output = run_cli(&["check", "invalid.sm"], &project.directory);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("Compilation failed"));
}

// Build and compiled artifact tests.

#[test]
fn cli_builds_compiled_artifact_successfully() {
    let project = TestProject::new();

    project.write_file(
        "program.sm",
        r#"
            set(score, 100)
            show(score)
        "#,
    );

    let output = run_cli(&["build", "program.sm"], &project.directory);

    assert!(
        output.status.success(),
        "CLI build failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let artifact_path = project.path("program.sema");

    assert!(
        artifact_path.exists(),
        "Build should generate a .sema artifact"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("Build successful"));
    assert!(stdout.contains("Format version: 1"));
}

#[test]
fn cli_runs_compiled_artifact_successfully() {
    let project = TestProject::new();

    project.write_file(
        "program.sm",
        r#"
            show("Running compiled SEMA program!")
        "#,
    );

    let build_output = run_cli(&["build", "program.sm"], &project.directory);

    assert!(
        build_output.status.success(),
        "Artifact build failed: {}",
        String::from_utf8_lossy(&build_output.stderr)
    );

    let run_output = run_cli(&["run", "program.sema"], &project.directory);

    assert!(
        run_output.status.success(),
        "Compiled artifact execution failed: {}",
        String::from_utf8_lossy(&run_output.stderr)
    );

    let stdout = String::from_utf8_lossy(&run_output.stdout);

    assert!(stdout.contains("Running compiled SEMA program!"));
    assert!(stdout.contains("EXECUTION COMPLETED"));
}

#[test]
fn cli_rejects_invalid_compiled_artifacts() {
    let project = TestProject::new();

    project.write_file("invalid.sema", "{ invalid json }");

    let output = run_cli(&["run", "invalid.sema"], &project.directory);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("Could not load compiled artifact"));
}

#[test]
fn cli_rejects_unsupported_compiled_artifact_versions() {
    let project = TestProject::new();

    project.write_file(
        "unsupported.sema",
        r#"
        {
            "format_version": 999,
            "statements": []
        }
        "#,
    );

    let output = run_cli(&["run", "unsupported.sema"], &project.directory);

    assert!(
        !output.status.success(),
        "CLI should reject unsupported artifact versions"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("Could not load compiled artifact"));
    assert!(stderr.contains("999"));
}
