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
    assert!(parse_source(source).is_err());
}

#[test]
fn unexpected_else_after_valid_statement_is_rejected() {
    let source = r#"
show("Hello")
else
    show("Unexpected else")
"#;
    assert!(parse_source(source).is_err());
}

#[test]
fn unexpected_end_is_rejected() {
    let source = r#"
show("Hello")
end
"#;
    assert!(parse_source(source).is_err());
}

#[test]
fn missing_if_end_is_rejected() {
    let source = r#"
if (10 > 5)
    show("Hello")
"#;
    assert!(parse_source(source).is_err());
}

#[test]
fn missing_closing_parenthesis_is_rejected() {
    let source = r#"
show("Hello"
"#;
    assert!(parse_source(source).is_err());
}
