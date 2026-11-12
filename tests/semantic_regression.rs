use rcompiler::lexer::tokenize;
use rcompiler::parser::Parser;
use rcompiler::semantic::{SemanticError, analyze};

fn analyze_source(source: &str) -> Result<(), Vec<SemanticError>> {
    let tokens = tokenize(source).expect("Source should tokenize successfully");

    let mut parser = Parser::new(&tokens);

    let statements = parser.parse().expect("Source should parse successfully");

    analyze(&statements)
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

fn assert_error_range(
    source: &str,
    expected_code: &str,
    expected_line: usize,
    expected_start_column: usize,
    expected_end_column: usize,
) {
    let errors = analyze_source(source).expect_err("Expected semantic errors");

    let error = errors
        .iter()
        .find(|error| error.code == expected_code)
        .unwrap_or_else(|| panic!("Expected {expected_code}, received: {:?}", errors));

    let range = error
        .range
        .as_ref()
        .unwrap_or_else(|| panic!("Expected a source range for {expected_code}"));

    assert_eq!(range.start.line, expected_line);
    assert_eq!(range.start.column, expected_start_column);
    assert_eq!(range.end.line, expected_line);
    assert_eq!(range.end.column, expected_end_column);
}

#[test]
fn undefined_variable_reports_sem001() {
    assert_error("show(missing_variable)", "SEM001");
}

#[test]
fn duplicate_constant_reports_sem002() {
    assert_error("const(MAX_SCORE, 100)\nconst(MAX_SCORE, 200)", "SEM002");
}

#[test]
fn constant_name_conflict_reports_sem003() {
    assert_error("set(MAX_SCORE, 50)\nconst(MAX_SCORE, 100)", "SEM003");
}

#[test]
fn constant_modification_reports_sem004() {
    assert_error("const(MAX_SCORE, 100)\nset(MAX_SCORE, 200)", "SEM004");
}

#[test]
fn undefined_function_reports_sem005() {
    assert_error("unknown_function()", "SEM005");
}

#[test]
fn duplicate_function_reports_sem006() {
    assert_error(
        "define(greet)\nshow(\"Hello\")\nend\ndefine(greet)\nshow(\"Welcome\")\nend",
        "SEM006",
    );
}

#[test]
fn wrong_function_argument_count_reports_sem007() {
    assert_error(
        "define(add, a, b)\nreturn(a + b)\nend\nset(result, add(10))",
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
        "define(test)\nconst(LOCAL_VALUE, 100)\nend\ntest()",
        "SEM010",
    );
}

#[test]
fn multiple_semantic_errors_are_accumulated() {
    let source = "show(first_missing)\nshow(second_missing)";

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

#[test]
fn duplicate_constant_points_to_second_declaration() {
    let source = "const(MAX_SCORE, 100)\nconst(MAX_SCORE, 200)";
    let errors = analyze_source(source).expect_err("Duplicate constant should fail");

    let error = errors
        .iter()
        .find(|error| error.code == "SEM002")
        .expect("Expected SEM002");

    assert_eq!(
        error.location.as_ref().map(|location| location.line),
        Some(2)
    );
}

#[test]
fn constant_modification_points_to_assignment() {
    let source = "const(MAX_SCORE, 100)\nset(MAX_SCORE, 200)";
    let errors = analyze_source(source).expect_err("Constant modification should fail");

    let error = errors
        .iter()
        .find(|error| error.code == "SEM004")
        .expect("Expected SEM004");

    assert_eq!(
        error.location.as_ref().map(|location| location.line),
        Some(2)
    );
}

#[test]
fn return_outside_function_points_to_return_statement() {
    let source = "return(100)";
    let errors = analyze_source(source).expect_err("Return outside function should fail");

    let error = errors
        .iter()
        .find(|error| error.code == "SEM008")
        .expect("Expected SEM008");

    assert_eq!(
        error.location.as_ref().map(|location| location.column),
        Some(1)
    );
}

// Source-range regression tests

#[test]
fn undefined_variable_has_exact_source_range() {
    assert_error_range("show(missing_variable)", "SEM001", 1, 6, 22);
}

#[test]
fn duplicate_constant_has_exact_identifier_range() {
    let source = "const(MAX_SCORE, 100)\nconst(MAX_SCORE, 200)";

    assert_error_range(source, "SEM002", 2, 7, 16);
}

#[test]
fn constant_modification_has_exact_identifier_range() {
    let source = "const(MAX_SCORE, 100)\nset(MAX_SCORE, 200)";

    assert_error_range(source, "SEM004", 2, 5, 14);
}

#[test]
fn undefined_array_assignment_has_exact_identifier_range() {
    assert_error_range("set(items[0], 1)", "SEM001", 1, 5, 10);
}

#[test]
fn duplicate_function_has_exact_identifier_range() {
    let source = "define(greet)\nshow(\"Hello\")\nend\ndefine(greet)\nshow(\"Welcome\")\nend";

    assert_error_range(source, "SEM006", 4, 8, 13);
}
