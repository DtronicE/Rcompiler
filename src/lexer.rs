#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    // Values
    Number(i64),
    String(String),
    Identifier(String),

    // Arithmetic
    Plus,
    Minus,
    Star,
    Slash,

    // Grouping and access
    LeftParen,
    RightParen,
    Comma,
    Dot,

    // Comparisons
    Equal,
    EqualEqual,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,

    // Commands
    Set,
    Show,
    Move,
    If,
    Else,
    End,
    Repeat,
    While,

    // Directions
    Up,
    Down,
    Left,
    Right,

    Eof,
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut position = 0;

    while position < chars.len() {
        let current = chars[position];

        // Ignore whitespace
        if current.is_whitespace() {
            position += 1;
            continue;
        }

        // Single-line comments: // ... end of line
        if current == '/' && chars.get(position + 1) == Some(&'/') {
            position += 2;

            while position < chars.len() && chars[position] != '\n' {
                position += 1;
            }

            continue;
        }

        // Multiline comments: /c ... c/
        if current == '/' && chars.get(position + 1) == Some(&'c') {
            position += 2;

            let mut closed = false;

            while position < chars.len() {
                if chars[position] == 'c' && chars.get(position + 1) == Some(&'/') {
                    position += 2;
                    closed = true;
                    break;
                }

                position += 1;
            }

            if !closed {
                return Err("Unclosed multiline comment. Expected 'c/'.".to_string());
            }

            continue;
        }

        // Numbers
        if current.is_ascii_digit() {
            let start = position;

            while position < chars.len() && chars[position].is_ascii_digit() {
                position += 1;
            }

            let number: String = chars[start..position].iter().collect();

            let value = number
                .parse::<i64>()
                .map_err(|_| format!("Invalid number: {}", number))?;

            tokens.push(Token::Number(value));
            continue;
        }

        // Strings
        if current == '"' {
            position += 1;
            let mut value = String::new();

            while position < chars.len() && chars[position] != '"' {
                if chars[position] == '\\' {
                    position += 1;

                    if position >= chars.len() {
                        return Err("Unclosed string escape".to_string());
                    }

                    match chars[position] {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        '"' => value.push('"'),
                        '\\' => value.push('\\'),
                        other => {
                            return Err(format!("Unknown string escape: \\{}", other));
                        }
                    }
                } else {
                    value.push(chars[position]);
                }

                position += 1;
            }

            if position >= chars.len() {
                return Err("Unclosed string".to_string());
            }

            tokens.push(Token::String(value));
            position += 1;
            continue;
        }

        // Keywords and identifiers
        if current.is_ascii_alphabetic() || current == '_' {
            let start = position;

            while position < chars.len()
                && (chars[position].is_ascii_alphanumeric() || chars[position] == '_')
            {
                position += 1;
            }

            let word: String = chars[start..position].iter().collect();

            let token = match word.as_str() {
                "set" => Token::Set,
                "show" => Token::Show,
                "move" => Token::Move,
                "if" => Token::If,
                "else" => Token::Else,
                "end" => Token::End,
                "repeat" => Token::Repeat,
                "while" => Token::While,
                "up" => Token::Up,
                "down" => Token::Down,
                "left" => Token::Left,
                "right" => Token::Right,
                _ => Token::Identifier(word),
            };

            tokens.push(token);
            continue;
        }

        // Operators and punctuation
        let next = chars.get(position + 1).copied();

        let token = match (current, next) {
            ('=', Some('=')) => {
                position += 2;
                Token::EqualEqual
            }
            ('!', Some('=')) => {
                position += 2;
                Token::NotEqual
            }
            ('<', Some('=')) => {
                position += 2;
                Token::LessEqual
            }
            ('>', Some('=')) => {
                position += 2;
                Token::GreaterEqual
            }
            ('=', _) => {
                position += 1;
                Token::Equal
            }
            ('<', _) => {
                position += 1;
                Token::Less
            }
            ('>', _) => {
                position += 1;
                Token::Greater
            }
            ('+', _) => {
                position += 1;
                Token::Plus
            }
            ('-', _) => {
                position += 1;
                Token::Minus
            }
            ('*', _) => {
                position += 1;
                Token::Star
            }
            ('/', _) => {
                position += 1;
                Token::Slash
            }
            ('(', _) => {
                position += 1;
                Token::LeftParen
            }
            (')', _) => {
                position += 1;
                Token::RightParen
            }
            (',', _) => {
                position += 1;
                Token::Comma
            }
            ('.', _) => {
                position += 1;
                Token::Dot
            }
            _ => {
                return Err(format!(
                    "Unexpected character '{}' at position {}",
                    current, position
                ));
            }
        };

        tokens.push(token);
    }

    tokens.push(Token::Eof);

    Ok(tokens)
}
