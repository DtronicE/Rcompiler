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
