use crate::lexer::Token;

#[derive(Debug, PartialEq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, PartialEq)]
pub enum Expr {
    Number(i64),

    Binary {
        left: Box<Expr>,
        operator: Operator,
        right: Box<Expr>,
    },
}

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn current(&self) -> &Token {
        self.tokens.get(self.position).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();

        if token != Token::Eof {
            self.position += 1;
        }

        token
    }

    pub fn parse(&mut self) -> Result<Expr, String> {
        let expression = self.parse_expression()?;

        if *self.current() != Token::Eof {
            return Err("Unexpected token after expression".to_string());
        }

        Ok(expression)
    }

    fn parse_expression(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_term()?;

        loop {
            let operator = match self.current() {
                Token::Plus => Operator::Add,
                Token::Minus => Operator::Subtract,
                _ => break,
            };

            self.advance();

            let right = self.parse_term()?;

            left = Expr::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_primary()?;

        loop {
            let operator = match self.current() {
                Token::Star => Operator::Multiply,
                Token::Slash => Operator::Divide,
                _ => break,
            };

            self.advance();

            let right = self.parse_primary()?;

            left = Expr::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.advance() {
            Token::Number(value) => Ok(Expr::Number(value)),

            Token::LeftParen => {
                let expression = self.parse_expression()?;

                if self.advance() != Token::RightParen {
                    return Err("Expected closing parenthesis".to_string());
                }

                Ok(expression)
            }

            token => Err(format!("Unexpected token: {:?}", token)),
        }
    }
}
