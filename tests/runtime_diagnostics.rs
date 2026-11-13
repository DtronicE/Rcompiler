use rcompiler::diagnostics::DiagnosticSeverity;
use rcompiler::evaluate_with_diagnostics;
use rcompiler::evaluator::GameAction;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should successfully tokenize the program");

    let mut parser = Parser::new(&tokens);

    let statements = parser
        .parse()
        .expect("Parser should successfully parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

#[test]
fn structured_runtime_error_contains_code_category_and_message() {
    let source = r#"
        set(score, 100)
        set(result, score / 0)
        show(result)
    "#;

    let statements = prepare(source);
    let diagnostic =
        evaluate_with_diagnostics(&statements).expect_err("Division by zero should fail");

    assert_eq!(diagnostic.code, "RUN001");
    assert_eq!(diagnostic.category, "RUNTIME");
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
    assert!(diagnostic.message.contains("Division by zero"));
}

#[test]
fn structured_runtime_error_preserves_source_location() {
    let source = r#"
        set(score, 100)
        set(result, score / 0)
        show(result)
    "#;

    let statements = prepare(source);
    let diagnostic =
        evaluate_with_diagnostics(&statements).expect_err("Division by zero should fail");

    let location = diagnostic
        .location
        .expect("Runtime diagnostic should contain a source location");

    assert_eq!(location.line, 3);
    assert!(location.column > 0);
}

#[test]
fn structured_runtime_error_preserves_function_error_location() {
    let source = r#"
        define(calculate)
            set(result, 100 / 0)
            return(result)
        end

        set(answer, calculate())
        show(answer)
    "#;

    let statements = prepare(source);
    let diagnostic =
        evaluate_with_diagnostics(&statements).expect_err("Function division by zero should fail");

    assert_eq!(diagnostic.code, "RUN001");
    assert!(diagnostic.message.contains("Division by zero"));

    let location = diagnostic
        .location
        .expect("Function runtime error should preserve its source location");

    assert_eq!(location.line, 3);
}

#[test]
fn structured_runtime_api_executes_valid_program() {
    let source = r#"
        set(score, 100)
        show(score)
    "#;

    let statements = prepare(source);
    let actions =
        evaluate_with_diagnostics(&statements).expect("Valid program should execute successfully");

    assert!(!actions.is_empty());
    assert!(
        actions.iter().any(|action| {
            matches!(action, GameAction::Located { .. } | GameAction::Show { .. })
        })
    );
}
