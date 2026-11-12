use rcompiler::{
    CompileDiagnosticError, CompileError, RunError, compile, compile_with_diagnostics, run,
};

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

// Source-aware semantic diagnostic regression tests.

#[test]
fn semantic_diagnostic_includes_original_source_line() {
    let source = "set(score, 100)\nshow(missing_variable)\n";

    let errors = match compile_with_diagnostics(source) {
        Err(CompileDiagnosticError::Semantic(errors)) => errors,
        other => panic!("Expected semantic errors, received: {:?}", other),
    };

    assert!(!errors.is_empty());

    let error = &errors[0];

    assert_eq!(
        error.source_line.as_deref(),
        Some("show(missing_variable)"),
        "Semantic diagnostic should preserve the original source line"
    );

    assert!(
        error.location.is_some(),
        "Semantic diagnostic should preserve its source location"
    );
}

#[test]
fn semantic_diagnostic_displays_source_line_and_caret() {
    let source = "set(score, 100)\nshow(missing_variable)\n";

    let errors = match compile_with_diagnostics(source) {
        Err(CompileDiagnosticError::Semantic(errors)) => errors,
        other => panic!("Expected semantic errors, received: {:?}", other),
    };

    let diagnostic = errors[0].diagnostic().to_string();

    assert!(
        diagnostic.contains("show(missing_variable)"),
        "Diagnostic should display the original source line: {}",
        diagnostic
    );

    assert!(
        diagnostic.contains("--> line 2"),
        "Diagnostic should report the correct source line: {}",
        diagnostic
    );

    assert!(
        diagnostic.contains('^'),
        "Diagnostic should include a caret: {}",
        diagnostic
    );
}

#[test]
fn multiple_semantic_errors_preserve_their_source_lines() {
    let source = "show(first_missing)\nshow(second_missing)\n";

    let errors = match compile_with_diagnostics(source) {
        Err(CompileDiagnosticError::Semantic(errors)) => errors,
        other => panic!("Expected semantic errors, received: {:?}", other),
    };

    assert!(errors.len() >= 2, "Expected at least two semantic errors");

    let source_lines: Vec<&str> = errors
        .iter()
        .filter_map(|error| error.source_line.as_deref())
        .collect();

    assert!(
        source_lines.contains(&"show(first_missing)"),
        "First error should retain its source line: {:?}",
        source_lines
    );

    assert!(
        source_lines.contains(&"show(second_missing)"),
        "Second error should retain its source line: {:?}",
        source_lines
    );
}
