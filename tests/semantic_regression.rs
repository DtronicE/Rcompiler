#![allow(dead_code)]

#[path = "../src/lexer.rs"]
mod lexer;

#[path = "../src/parser.rs"]
mod parser;

#[path = "../src/semantic.rs"]
mod semantic;

use parser::Parser;

fn analyze_source(source: &str) -> Result<(), Vec<semantic::SemanticError>> {
    let tokens = lexer::tokenize(source).expect("Source should tokenize successfully");

    let mut parser = Parser::new(&tokens);

    let statements = parser.parse().expect("Source should parse successfully");

    semantic::analyze(&statements)
}

fn assert_error(source: &str, expected_code: &str) {
    let errors = match analyze_source(source) {
        Err(errors) => errors,
        Ok(()) => panic!("Expected {expected_code}"),
    };

    assert!(
        errors.iter().any(|error| error.code == expected_code),
        "Expected {expected_code}, received: {:?}",
        errors
    );
}

#[test]
fn undefined_variable_reports_sem001() {
    assert_error("show(missing_variable)", "SEM001");
}

#[test]
fn duplicate_constant_reports_sem002() {
    assert_error(
        r#"
        const(MAX_SCORE, 100)
        const(MAX_SCORE, 200)
        "#,
        "SEM002",
    );
}

#[test]
fn constant_name_conflict_reports_sem003() {
    assert_error(
        r#"
        set(MAX_SCORE, 50)
        const(MAX_SCORE, 100)
        "#,
        "SEM003",
    );
}

#[test]
fn constant_modification_reports_sem004() {
    assert_error(
        r#"
        const(MAX_SCORE, 100)
        set(MAX_SCORE, 200)
        "#,
        "SEM004",
    );
}

#[test]
fn undefined_function_reports_sem005() {
    assert_error("unknown_function()", "SEM005");
}

#[test]
fn duplicate_function_reports_sem006() {
    assert_error(
        r#"
        define(greet)
            show("Hello")
        end

        define(greet)
            show("Welcome")
        end
        "#,
        "SEM006",
    );
}

#[test]
fn wrong_function_argument_count_reports_sem007() {
    assert_error(
        r#"
        define(add, a, b)
            return(a + b)
        end

        set(result, add(10))
        "#,
        "SEM007",
    );
}

#[test]
fn return_outside_function_reports_sem008() {
    assert_error("return(100)", "SEM008");
}

#[test]
fn invalid_builtin_usage_reports_sem009() {
    assert_error("show(length())", "SEM009");
}

#[test]
fn constant_declaration_inside_function_reports_sem010() {
    assert_error(
        r#"
        define(test)
            const(LOCAL_VALUE, 100)
        end

        test()
        "#,
        "SEM010",
    );
}

#[test]
fn multiple_semantic_errors_are_accumulated() {
    let source = r#"
        show(first_missing)
        show(second_missing)
    "#;

    let errors =
        analyze_source(source).expect_err("Undefined variables should produce semantic errors");

    assert!(
        errors.len() >= 2,
        "Expected multiple semantic errors, received: {:?}",
        errors
    );

    assert!(
        errors.iter().all(|error| error.code == "SEM001"),
        "Expected SEM001 for both errors, received: {:?}",
        errors
    );
}
