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

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = source.chars().peekable();

    while let Some(&ch) = chars.peek() {
        match ch {
            ' ' | '\t' | '\r' | '\n' => {
                chars.next();
            }

            '/' => {
                chars.next();

                match chars.peek() {
                    Some('/') => {
                        chars.next();

                        while let Some(c) = chars.next() {
                            if c == '\n' {
                                break;
                            }
                        }
                    }

                    Some('c') => {
                        chars.next();

                        let mut previous = ' ';
                        let mut closed = false;

                        while let Some(c) = chars.next() {
                            if previous == 'c' && c == '/' {
                                closed = true;
                                break;
                            }

                            previous = c;
                        }

                        if !closed {
                            return Err("Unterminated multiline comment. Expected c/".to_string());
                        }
                    }

                    _ => tokens.push(Token::Divide),
                }
            }

            '(' => {
                chars.next();
                tokens.push(Token::LeftParen);
            }

            ')' => {
                chars.next();
                tokens.push(Token::RightParen);
            }

            '[' => {
                chars.next();
                tokens.push(Token::LeftBracket);
            }

            ']' => {
                chars.next();
                tokens.push(Token::RightBracket);
            }

            ',' => {
                chars.next();
                tokens.push(Token::Comma);
            }

            '+' => {
                chars.next();
                tokens.push(Token::Plus);
            }

            '-' => {
                chars.next();
                tokens.push(Token::Minus);
            }

            '*' => {
                chars.next();
                tokens.push(Token::Multiply);
            }

            '=' => {
                chars.next();

                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::EqualEqual);
                } else {
                    tokens.push(Token::Equal);
                }
            }

            '!' => {
                chars.next();

                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::NotEqual);
                } else {
                    return Err("Unexpected character: !".to_string());
                }
            }

            '<' => {
                chars.next();

                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::LessEqual);
                } else {
                    tokens.push(Token::Less);
                }
            }

            '>' => {
                chars.next();

                if chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(Token::GreaterEqual);
                } else {
                    tokens.push(Token::Greater);
                }
            }

            '.' => {
                chars.next();
                tokens.push(Token::Dot);
            }

            '"' => {
                chars.next();

                let mut value = String::new();
                let mut closed = false;

                while let Some(c) = chars.next() {
                    if c == '"' {
                        closed = true;
                        break;
                    }

                    value.push(c);
                }

                if !closed {
                    return Err("Unterminated string".to_string());
                }

                tokens.push(Token::String(value));
            }

            '0'..='9' => {
                let mut number = String::new();

                while let Some(&c) = chars.peek() {
                    if c.is_ascii_digit() {
                        number.push(c);
                        chars.next();
                    } else {
                        break;
                    }
                }

                let value = number
                    .parse::<i64>()
                    .map_err(|_| "Invalid number".to_string())?;

                tokens.push(Token::Number(value));
            }

            _ if ch.is_alphabetic() || ch == '_' => {
                let mut identifier = String::new();

                while let Some(&c) = chars.peek() {
                    if c.is_alphanumeric() || c == '_' {
                        identifier.push(c);
                        chars.next();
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
                    "true" => Token::True,
                    "false" => Token::False,
                    "and" => Token::And,
                    "or" => Token::Or,
                    "not" => Token::Not,
                    _ => Token::Identifier(identifier),
                };

                tokens.push(token);
            }

            _ => {
                return Err(format!("Unexpected character: {}", ch));
            }
        }
    }

    tokens.push(Token::Eof);

    Ok(tokens)
}
