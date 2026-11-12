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
