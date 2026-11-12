pub use crate::diagnostics::SourceLocation;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity, SourceRange};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct SpannedToken {
    pub token: Token,
    pub location: SourceLocation,
    pub range: SourceRange,
    pub source_line: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LexicalErrorKind {
    UnexpectedCharacter,
    UnterminatedString,
    UnterminatedMultilineComment,
    InvalidNumber,
}

impl LexicalErrorKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnexpectedCharacter => "LEX001",
            Self::UnterminatedString => "LEX002",
            Self::UnterminatedMultilineComment => "LEX003",
            Self::InvalidNumber => "LEX004",
        }
    }

    pub fn category(&self) -> &'static str {
        "LEXICAL"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LexicalError {
    pub kind: LexicalErrorKind,
    pub code: Box<str>,
    pub category: Box<str>,
    pub message: Box<str>,
    pub suggestion: Box<str>,
    pub location: Box<SourceLocation>,
    pub range: Box<SourceRange>,
    pub source_line: Box<str>,
}

impl fmt::Display for LexicalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let diagnostic = Diagnostic::new(
            self.code.to_string(),
            self.category.to_string(),
            DiagnosticSeverity::Error,
            self.message.to_string(),
            self.suggestion.to_string(),
            Some((*self.location).clone()),
        )
        .with_range((*self.range).clone())
        .with_source_line(self.source_line.to_string());

        write!(formatter, "{}", diagnostic)
    }
}

impl std::error::Error for LexicalError {}

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Identifier(String),
    Number(i64),
    String(String),
    True,
    False,
    Set,
    Const,
    Show,
    Move,
    If,
    Else,
    End,
    Repeat,
    While,
    Define,
    Return,
    Import,
    And,
    Or,
    Not,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Plus,
    Minus,
    Multiply,
    Divide,
    Equal,
    EqualEqual,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    Dot,
    Eof,
}

struct Lexer {
    chars: Vec<char>,
    source_lines: Vec<String>,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            source_lines: source.lines().map(str::to_string).collect(),
            position: 0,
            line: 1,
            column: 1,
        }
    }

    fn current(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.current()?;
        self.position += 1;

        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }

        Some(ch)
    }

    fn location(&self) -> SourceLocation {
        SourceLocation {
            line: self.line,
            column: self.column,
        }
    }

    fn source_line(&self, location: &SourceLocation) -> String {
        self.source_lines
            .get(location.line.saturating_sub(1))
            .cloned()
            .unwrap_or_default()
    }

    fn add_token(&self, tokens: &mut Vec<SpannedToken>, token: Token, start: SourceLocation) {
        let end = self.location();
        let source_line = self.source_line(&start);

        let range = SourceRange {
            start: start.clone(),
            end,
        };

        tokens.push(SpannedToken {
            token,
            location: start,
            range,
            source_line,
        });
    }

    fn error(
        &self,
        kind: LexicalErrorKind,
        message: String,
        suggestion: String,
        range: SourceRange,
    ) -> LexicalError {
        let source_line = self.source_line(&range.start);
        let location = range.start.clone();

        LexicalError {
            code: kind.code().into(),
            category: kind.category().into(),
            kind,
            message: message.into_boxed_str(),
            suggestion: suggestion.into_boxed_str(),
            location: Box::new(location),
            range: Box::new(range),
            source_line: source_line.into_boxed_str(),
        }
    }

    fn tokenize(mut self) -> Result<Vec<SpannedToken>, LexicalError> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.current() {
            if ch.is_whitespace() {
                self.advance();
                continue;
            }

            let location = self.location();

            match ch {
                '/' => {
                    self.advance();

                    match self.current() {
                        Some('/') => {
                            self.advance();

                            while let Some(c) = self.current() {
                                self.advance();

                                if c == '\n' {
                                    break;
                                }
                            }
                        }

                        Some('c') => {
                            self.advance();

                            let mut closed = false;

                            while let Some(c) = self.advance() {
                                if c == '/'
                                    && self.position >= 2
                                    && self.chars[self.position - 2] == 'c'
                                {
                                    closed = true;
                                    break;
                                }
                            }

                            if !closed {
                                return Err(self.error(
                                    LexicalErrorKind::UnterminatedMultilineComment,
                                    "Unterminated multiline comment.".to_string(),
                                    "Close the comment using c/.".to_string(),
                                    SourceRange {
                                        start: location,
                                        end: self.location(),
                                    },
                                ));
                            }
                        }

                        _ => {
                            self.add_token(&mut tokens, Token::Divide, location);
                        }
                    }
                }

                '(' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::LeftParen, location);
                }

                ')' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::RightParen, location);
                }

                '[' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::LeftBracket, location);
                }

                ']' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::RightBracket, location);
                }

                ',' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::Comma, location);
                }

                '+' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::Plus, location);
                }

                '-' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::Minus, location);
                }

                '*' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::Multiply, location);
                }

                '=' => {
                    self.advance();

                    let token = if self.current() == Some('=') {
                        self.advance();
                        Token::EqualEqual
                    } else {
                        Token::Equal
                    };

                    self.add_token(&mut tokens, token, location);
                }

                '!' => {
                    self.advance();

                    if self.current() == Some('=') {
                        self.advance();
                        self.add_token(&mut tokens, Token::NotEqual, location);
                    } else {
                        return Err(self.error(
                            LexicalErrorKind::UnexpectedCharacter,
                            "Unexpected character '!'. Only '!=' is supported.".to_string(),
                            "Use '!=' for a not-equal comparison.".to_string(),
                            SourceRange {
                                start: location,
                                end: self.location(),
                            },
                        ));
                    }
                }

                '<' => {
                    self.advance();

                    let token = if self.current() == Some('=') {
                        self.advance();
                        Token::LessEqual
                    } else {
                        Token::Less
                    };

                    self.add_token(&mut tokens, token, location);
                }

                '>' => {
                    self.advance();

                    let token = if self.current() == Some('=') {
                        self.advance();
                        Token::GreaterEqual
                    } else {
                        Token::Greater
                    };

                    self.add_token(&mut tokens, token, location);
                }

                '.' => {
                    self.advance();
                    self.add_token(&mut tokens, Token::Dot, location);
                }

                '"' => {
                    self.advance();

                    let mut value = String::new();
                    let mut closed = false;

                    while let Some(c) = self.current() {
                        if c == '"' {
                            self.advance();
                            closed = true;
                            break;
                        }

                        value.push(c);
                        self.advance();
                    }

                    if !closed {
                        return Err(self.error(
                            LexicalErrorKind::UnterminatedString,
                            "Unterminated string.".to_string(),
                            "Add a closing double quote (\") to finish the string.".to_string(),
                            SourceRange {
                                start: location,
                                end: self.location(),
                            },
                        ));
                    }

                    self.add_token(&mut tokens, Token::String(value), location);
                }

                '0'..='9' => {
                    let mut number = String::new();

                    while let Some(c) = self.current() {
                        if c.is_ascii_digit() {
                            number.push(c);
                            self.advance();
                        } else {
                            break;
                        }
                    }

                    let end = self.location();

                    let value = number.parse::<i64>().map_err(|_| {
                        self.error(
                            LexicalErrorKind::InvalidNumber,
                            format!("Invalid or out-of-range number '{}'.", number),
                            "Use a whole number within the supported i64 range.".to_string(),
                            SourceRange {
                                start: location.clone(),
                                end,
                            },
                        )
                    })?;

                    self.add_token(&mut tokens, Token::Number(value), location);
                }

                _ if ch.is_alphabetic() || ch == '_' => {
                    let mut identifier = String::new();

                    while let Some(c) = self.current() {
                        if c.is_alphanumeric() || c == '_' {
                            identifier.push(c);
                            self.advance();
                        } else {
                            break;
                        }
                    }

                    let token = match identifier.as_str() {
                        "set" => Token::Set,
                        "const" => Token::Const,
                        "show" => Token::Show,
                        "move" => Token::Move,
                        "if" => Token::If,
                        "else" => Token::Else,
                        "end" => Token::End,
                        "repeat" => Token::Repeat,
                        "while" => Token::While,
                        "define" => Token::Define,
                        "return" => Token::Return,
                        "import" => Token::Import,
                        "true" => Token::True,
                        "false" => Token::False,
                        "and" => Token::And,
                        "or" => Token::Or,
                        "not" => Token::Not,
                        _ => Token::Identifier(identifier),
                    };

                    self.add_token(&mut tokens, token, location);
                }

                _ => {
                    self.advance();

                    return Err(self.error(
                        LexicalErrorKind::UnexpectedCharacter,
                        format!("Unexpected character '{}'.", ch),
                        "Remove this character or replace it with a supported Sema symbol."
                            .to_string(),
                        SourceRange {
                            start: location,
                            end: self.location(),
                        },
                    ));
                }
            }
        }

        let eof_location = self.location();
        self.add_token(&mut tokens, Token::Eof, eof_location);

        Ok(tokens)
    }
}

/// Tokenizes Sema source and returns structured lexical errors.
pub fn tokenize_with_diagnostics(source: &str) -> Result<Vec<SpannedToken>, LexicalError> {
    Lexer::new(source).tokenize()
}

/// Tokenizes Sema source while preserving the original String error API.
pub fn tokenize(source: &str) -> Result<Vec<SpannedToken>, String> {
    tokenize_with_diagnostics(source).map_err(|error| error.to_string())
}
