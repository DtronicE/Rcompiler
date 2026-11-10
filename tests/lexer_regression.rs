use rcompiler::lexer::tokenize;

#[test]
fn recognizes_boolean_keywords() {
    let tokens = tokenize("set(active, true) set(paused, false)").unwrap();

    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::True))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::False))
    );
}

#[test]
fn recognizes_comparison_operators() {
    let tokens = tokenize("show(10 == 10) show(5 != 3) show(2 <= 4) show(8 >= 6)").unwrap();

    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::EqualEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::NotEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::LessEqual))
    );
    assert!(
        tokens
            .iter()
            .any(|token| matches!(token.token, rcompiler::lexer::Token::GreaterEqual))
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
