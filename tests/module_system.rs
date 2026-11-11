use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rcompiler::artifact::CompiledArtifact;
use rcompiler::evaluator;
use rcompiler::{CompileDiagnosticError, compile_file_with_diagnostics, run_file};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn create_project() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let directory =
        std::env::temp_dir().join(format!("sema_module_test_{}_{}", std::process::id(), id));

    fs::create_dir_all(directory.join("modules"))
        .expect("Test project directory should be created");

    directory
}

fn write_file(path: impl AsRef<Path>, contents: &str) {
    fs::write(path, contents).expect("Test file should be written");
}

#[test]
fn imported_module_function_compiles_and_executes() {
    let project = create_project();

    write_file(
        project.join("modules/math.sm"),
        r#"
define(greet)
    show("Hello from math!")
end
"#,
    );

    let main = project.join("main.sm");

    write_file(
        &main,
        r#"
import math

math.greet()
"#,
    );

    let program = compile_file_with_diagnostics(&main).expect("Imported module should compile");

    assert!(!program.is_empty());

    let actions = run_file(&main).expect("Imported module function should execute");

    assert!(!actions.is_empty());

    fs::remove_dir_all(project).ok();
}

#[test]
fn missing_module_reports_module_error() {
    let project = create_project();
    let main = project.join("main.sm");

    write_file(
        &main,
        r#"
import missing
"#,
    );

    let result = compile_file_with_diagnostics(&main);

    assert!(matches!(result, Err(CompileDiagnosticError::Module(_))));

    fs::remove_dir_all(project).ok();
}

#[test]
fn circular_imports_are_rejected() {
    let project = create_project();

    write_file(project.join("modules/first.sm"), "import second\n");

    write_file(project.join("modules/second.sm"), "import first\n");

    let main = project.join("main.sm");

    write_file(&main, "import first\n");

    let result = compile_file_with_diagnostics(&main);

    assert!(matches!(result, Err(CompileDiagnosticError::Module(_))));

    fs::remove_dir_all(project).ok();
}

#[test]
fn transitive_module_imports_work() {
    let project = create_project();

    write_file(
        project.join("modules/helper.sm"),
        r#"
define(greet)
    show("Hello through helper!")
end
"#,
    );

    write_file(
        project.join("modules/math.sm"),
        r#"
import helper

define(start)
    helper.greet()
end
"#,
    );

    let main = project.join("main.sm");

    write_file(
        &main,
        r#"
import math

math.start()
"#,
    );

    let actions = run_file(&main).expect("Transitive module imports should execute");

    assert!(!actions.is_empty());

    fs::remove_dir_all(project).ok();
}

#[test]
fn duplicate_imports_are_handled_safely() {
    let project = create_project();

    write_file(
        project.join("modules/math.sm"),
        r#"
define(greet)
    show("Hello!")
end
"#,
    );

    let main = project.join("main.sm");

    write_file(
        &main,
        r#"
import math
import math

math.greet()
"#,
    );

    let result = compile_file_with_diagnostics(&main);

    assert!(result.is_ok());

    fs::remove_dir_all(project).ok();
}

#[test]
fn module_top_level_executable_statements_are_rejected() {
    let project = create_project();

    write_file(
        project.join("modules/math.sm"),
        r#"
show("This should not execute during import")

define(greet)
    show("Hello!")
end
"#,
    );

    let main = project.join("main.sm");

    write_file(&main, "import math\n");

    let result = compile_file_with_diagnostics(&main);

    assert!(matches!(result, Err(CompileDiagnosticError::Module(_))));

    fs::remove_dir_all(project).ok();
}

// Compiled artifact and module integration tests.

#[test]
fn compiled_artifact_preserves_transitive_imported_modules() {
    let project = create_project();

    // Create a helper module.
    write_file(
        project.join("modules/helper.sm"),
        r#"
define(greet)
    show("Hello through compiled modules!")
end
"#,
    );

    // Create a module that imports the helper.
    write_file(
        project.join("modules/math.sm"),
        r#"
import helper

define(start)
    helper.greet()
end
"#,
    );

    // Create the root program.
    let main = project.join("main.sm");

    write_file(
        &main,
        r#"
import math

math.start()
"#,
    );

    // Compile the complete program, including imported modules.
    let statements =
        compile_file_with_diagnostics(&main).expect("Program with modules should compile");

    assert!(!statements.is_empty());

    // Serialize the compiled program into an artifact.
    let artifact = CompiledArtifact::new(statements);

    let json = artifact
        .to_json()
        .expect("Compiled artifact should serialize");

    let artifact_path = project.join("program.sema");

    write_file(&artifact_path, &json);

    // Remove the original modules to verify that the artifact
    // contains the compiled module functions itself.
    fs::remove_dir_all(project.join("modules"))
        .expect("Original module directory should be removable");

    // Restore the artifact from disk.
    let saved_json =
        fs::read_to_string(&artifact_path).expect("Compiled artifact should be readable");

    let restored =
        CompiledArtifact::from_json(&saved_json).expect("Compiled artifact should deserialize");

    // Execute without the original module files.
    let actions = evaluator::evaluate(&restored.statements)
        .expect("Compiled artifact should execute without source modules");

    // Verify that the transitive imported function actually executed.
    let history = format!("{:?}", actions);

    assert!(
        history.contains("Hello through compiled modules!"),
        "Expected the imported helper function to execute. History: {}",
        history
    );

    fs::remove_dir_all(project).ok();
}
