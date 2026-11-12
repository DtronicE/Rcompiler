use rcompiler::lexer::{Token, tokenize};

#[test]
fn recognizes_boolean_keywords() {
    let tokens = tokenize("set(active, true) set(paused, false)").unwrap();

    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::True))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::False))
    );
}

#[test]
fn recognizes_comparison_operators() {
    let tokens = tokenize("show(10 == 10) show(5 != 3) show(2 <= 4) show(8 >= 6)").unwrap();

    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::EqualEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::NotEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::LessEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, Token::GreaterEqual))
    );
}

#[test]
fn unterminated_string_is_rejected() {
    assert!(tokenize("show(\"Hello)").is_err());
}

#[test]
fn invalid_character_is_rejected() {
    assert!(tokenize("show(@)").is_err());
}

#[test]
fn unterminated_multiline_comment_is_rejected() {
    assert!(tokenize("/c this comment never closes").is_err());
}

#[test]
fn identifier_token_has_correct_source_range() {
    let tokens = tokenize("hello").unwrap();
    let token = &tokens[0];

    assert!(matches!(&token.token, Token::Identifier(name) if name == "hello"));
    assert_eq!(token.range.start.line, 1);
    assert_eq!(token.range.start.column, 1);
    assert_eq!(token.range.end.line, 1);
    assert_eq!(token.range.end.column, 6);
}

#[test]
fn multiline_token_has_correct_source_range() {
    let tokens = tokenize("show(\n  hello\n)").unwrap();

    let token = tokens
        .iter()
        .find(|token| matches!(&token.token, Token::Identifier(name) if name == "hello"))
        .unwrap();

    assert_eq!(token.range.start.line, 2);
    assert_eq!(token.range.start.column, 3);
    assert_eq!(token.range.end.line, 2);
    assert_eq!(token.range.end.column, 8);
}

#[test]
fn multi_character_operator_has_correct_source_range() {
    let tokens = tokenize("a == b").unwrap();

    let token = tokens
        .iter()
        .find(|token| matches!(token.token, Token::EqualEqual))
        .unwrap();

    assert_eq!(token.range.start.line, 1);
    assert_eq!(token.range.start.column, 3);
    assert_eq!(token.range.end.line, 1);
    assert_eq!(token.range.end.column, 5);
}

#[test]
fn string_range_includes_quotes() {
    let tokens = tokenize("\"hello\"").unwrap();
    let token = &tokens[0];

    assert!(matches!(&token.token, Token::String(value) if value == "hello"));
    assert_eq!(token.range.start.column, 1);
    assert_eq!(token.range.end.column, 8);
}

#[test]
fn eof_token_has_zero_width_range() {
    let tokens = tokenize("hello").unwrap();
    let eof = tokens.last().unwrap();

    assert!(matches!(eof.token, Token::Eof));
    assert_eq!(eof.range.start.line, eof.range.end.line);
    assert_eq!(eof.range.start.column, eof.range.end.column);
}

#[test]
fn lexical_error_has_correct_source_range() {
    let error = rcompiler::lexer::tokenize_with_diagnostics("show(@)").unwrap_err();

    assert_eq!(error.range.start.line, 1);
    assert_eq!(error.range.start.column, 6);
    assert_eq!(error.range.end.line, 1);
    assert_eq!(error.range.end.column, 7);
    assert_eq!(error.location.line, error.range.start.line);
    assert_eq!(error.location.column, error.range.start.column);
}
