#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Number(i64),
    Plus,
    Minus,
    Star,
    Slash,
    LeftParen,
    RightParen,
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

        // Recognize numbers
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

        // Recognize operators and parentheses
        let token = match current {
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Star,
            '/' => Token::Slash,
            '(' => Token::LeftParen,
            ')' => Token::RightParen,

            _ => {
                return Err(format!(
                    "Unexpected character '{}' at position {}",
                    current, position
                ));
            }
        };

        tokens.push(token);
        position += 1;
    }

    tokens.push(Token::Eof);

    Ok(tokens)
}
