use rcompiler::{
    CompileDiagnosticError, CompileError, RunError, compile, compile_with_diagnostics, run,
};

use rcompiler::artifact::{ARTIFACT_FORMAT_VERSION, ArtifactError, CompiledArtifact};

// Compiler pipeline tests.

#[test]
fn valid_program_compiles_successfully() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let result = compile(source);

    assert!(result.is_ok());
}

#[test]
fn lexical_errors_are_classified_correctly() {
    let result = compile("show(@)");

    assert!(matches!(result, Err(CompileError::Lexical(_))));
}

#[test]
fn syntax_errors_are_classified_correctly() {
    let result = compile("show(\"Hello\"");

    assert!(matches!(result, Err(CompileError::Syntax(_))));
}

#[test]
fn semantic_errors_are_classified_correctly() {
    let result = compile("show(missing_variable)");

    assert!(matches!(result, Err(CompileError::Semantic(_))));
}

#[test]
fn multiple_semantic_errors_are_preserved() {
    let source = r#"
        show(first_missing)
        show(second_missing)
    "#;

    let errors = match compile(source) {
        Err(CompileError::Semantic(errors)) => errors,
        other => panic!("Expected semantic errors, received: {:?}", other),
    };

    assert!(errors.len() >= 2);
}

#[test]
fn compiled_program_can_be_executed() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let program = compile(source).expect("Program should compile");

    let actions =
        rcompiler::evaluator::evaluate(&program).expect("Compiled program should execute");

    assert!(!actions.is_empty());
}

#[test]
fn run_executes_valid_program_successfully() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let actions = run(source).expect("Program should run successfully");

    assert!(!actions.is_empty());
}

#[test]
fn run_reports_runtime_errors() {
    let source = r#"
        set(result, 100 / 0)
        show(result)
    "#;

    let result = run(source);

    assert!(matches!(result, Err(RunError::Runtime(_))));
}

// Structured compiler API regression tests.

#[test]
fn structured_api_reports_lexical_errors() {
    let result = compile_with_diagnostics("show(@)");

    assert!(matches!(result, Err(CompileDiagnosticError::Lexical(_))));
}

#[test]
fn structured_api_reports_syntax_errors() {
    let result = compile_with_diagnostics("show(\"Hello\"");

    assert!(matches!(result, Err(CompileDiagnosticError::Syntax(_))));
}

#[test]
fn structured_api_reports_semantic_errors() {
    let result = compile_with_diagnostics("show(missing_variable)");

    assert!(matches!(result, Err(CompileDiagnosticError::Semantic(_))));
}

#[test]
fn structured_api_compiles_valid_programs() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let result = compile_with_diagnostics(source);

    assert!(result.is_ok());
}

// Compiled artifact regression tests.

#[test]
fn compiled_artifact_serializes_and_deserializes_successfully() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let statements = compile(source).expect("Program should compile");

    let artifact = CompiledArtifact::new(statements);

    let json = artifact
        .to_json()
        .expect("Artifact should serialize successfully");

    let restored =
        CompiledArtifact::from_json(&json).expect("Artifact should deserialize successfully");

    assert_eq!(restored.format_version, ARTIFACT_FORMAT_VERSION);
    assert_eq!(
        format!("{:?}", restored.statements),
        format!("{:?}", artifact.statements)
    );
}

#[test]
fn compiled_artifact_rejects_invalid_json() {
    let result = CompiledArtifact::from_json("{ invalid json }");

    assert!(matches!(result, Err(ArtifactError::InvalidJson(_))));
}

#[test]
fn compiled_artifact_rejects_unsupported_format_versions() {
    let json = r#"{
        "format_version": 999,
        "statements": []
    }"#;

    let result = CompiledArtifact::from_json(json);

    assert!(matches!(
        result,
        Err(ArtifactError::UnsupportedVersion {
            expected: ARTIFACT_FORMAT_VERSION,
            found: 999
        })
    ));
}

#[test]
fn source_and_compiled_artifact_produce_identical_execution_histories() {
    let source = r#"
        set(score, 100)
        set(score, score + 50)
        show(score)
    "#;

    // Execute the original source.
    let source_statements = compile(source).expect("Source should compile");

    let source_actions =
        rcompiler::evaluator::evaluate(&source_statements).expect("Source program should execute");

    // Compile, serialize, and restore the artifact.
    let artifact = CompiledArtifact::new(source_statements);

    let json = artifact.to_json().expect("Artifact should serialize");

    let restored = CompiledArtifact::from_json(&json).expect("Artifact should deserialize");

    // Execute the restored compiled artifact.
    let artifact_actions = rcompiler::evaluator::evaluate(&restored.statements)
        .expect("Compiled artifact should execute");

    // Compare the complete execution histories.
    assert_eq!(
        format!("{:?}", source_actions),
        format!("{:?}", artifact_actions),
        "Source and compiled artifact execution histories should match"
    );
}
