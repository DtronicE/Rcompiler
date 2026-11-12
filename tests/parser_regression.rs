use rcompiler::lexer::tokenize;
use rcompiler::parser::Parser;

fn parse_source(source: &str) -> Result<(), String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens);
    parser.parse().map(|_| ())
}

#[test]
fn unexpected_else_is_rejected() {
    let source = r#"
else
    show("Unexpected else")
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR001"));
    assert!(error.contains("SYNTAX"));
}

#[test]
fn unexpected_else_after_valid_statement_is_rejected() {
    let source = r#"
show("Hello")
else
    show("Unexpected else")
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR001"));
}

#[test]
fn unexpected_end_is_rejected() {
    let source = r#"
show("Hello")
end
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR001"));
}

#[test]
fn missing_if_end_is_rejected() {
    let source = r#"
if (10 > 5)
    show("Hello")
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR008"));
    assert!(error.contains("help:"));
}

#[test]
fn missing_closing_parenthesis_is_rejected() {
    let source = r#"
show("Hello"
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR002"));
    assert!(error.contains("line"));
}

#[test]
fn missing_closing_bracket_reports_par003() {
    let source = r#"
set(items, [1, 2, 3)
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR003"));
}

#[test]
fn invalid_constant_name_reports_par006() {
    let source = r#"
const(lowercase, 10)
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR006"));
}

#[test]
fn duplicate_function_parameter_reports_par007() {
    let source = r#"
define(add, value, value)
    return(value)
end
"#;

    let error = parse_source(source).unwrap_err();
    assert!(error.contains("PAR007"));
}

#[test]
fn empty_show_argument_reports_expected_expression() {
    let error = parse_source(
        "show()
",
    )
    .unwrap_err();
    assert!(error.contains("PAR009"));
    assert!(error.contains("Expected an expression"));
}

#[test]
fn missing_set_value_reports_expected_expression() {
    let error = parse_source(
        "set(value, )
",
    )
    .unwrap_err();
    assert!(error.contains("PAR009"));
    assert!(error.contains("Expected an expression"));
}

#[test]
fn missing_right_operand_reports_expected_expression() {
    let error = parse_source(
        "show(1 + )
",
    )
    .unwrap_err();
    assert!(error.contains("PAR009"));
    assert!(error.contains("Expected an expression"));
}

#[test]
fn trailing_comma_in_function_call_reports_par010() {
    let error = parse_source(
        "print_value(1,)
",
    )
    .unwrap_err();
    assert!(error.contains("PAR010"));
    assert!(error.contains("trailing comma"));
}

#[test]
fn trailing_comma_in_array_reports_par010() {
    let error = parse_source(
        "show([1,])
",
    )
    .unwrap_err();
    assert!(error.contains("PAR010"));
    assert!(error.contains("trailing comma"));
}

#[test]
fn trailing_comma_in_function_parameters_reports_par010() {
    let error = parse_source(
        "define(example, value,)
end
",
    )
    .unwrap_err();
    assert!(error.contains("PAR010"));
    assert!(error.contains("trailing comma"));
}

#[test]
fn missing_expression_error_includes_source_line_and_caret() {
    let error = parse_source(
        "show(
    )
",
    )
    .unwrap_err();
    assert!(error.contains("PAR009"));
    assert!(error.contains("    )"));
    assert!(error.contains('^'));
}
