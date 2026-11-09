use crate::lexer::Token;

#[derive(Debug, Clone, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(i64),
    String(String),
    Variable(String),

    Binary {
        left: Box<Expr>,
        operator: Operator,
        right: Box<Expr>,
    },

    Compare {
        left: Box<Expr>,
        operator: Comparison,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Set {
        name: String,
        value: Expr,
    },

    Show {
        value: Expr,
    },

    Move {
        direction: Direction,
        distance: Expr,
    },

    If {
        condition: Expr,
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },

    Repeat {
        count: Expr,
        body: Vec<Statement>,
    },

    While {
        condition: Expr,
        body: Vec<Statement>,
    },
}

pub fn parse(tokens: &[Token]) -> Result<Vec<Statement>, String> {
    let mut parser = Parser {
        tokens,
        position: 0,
    };

    parser.parse_statements(false)
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
}

impl<'a> Parser<'a> {
    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn advance(&mut self) {
        if !matches!(self.current(), Token::Eof) {
            self.position += 1;
        }
    }

    fn expect(&mut self, expected: Token) -> Result<(), String> {
        if self.current() == &expected {
            self.advance();
            Ok(())
        } else {
            Err(format!(
                "Expected {:?}, found {:?}",
                expected,
                self.current()
            ))
        }
    }

    fn parse_statements(&mut self, inside_block: bool) -> Result<Vec<Statement>, String> {
        let mut statements = Vec::new();

        loop {
            match self.current() {
                Token::Eof => {
                    if inside_block {
                        return Err("Expected 'end' to close the block".to_string());
                    }

                    break;
                }

                Token::Else | Token::End => break,

                _ => statements.push(self.parse_statement()?),
            }
        }

        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        match self.current() {
            Token::Set => self.parse_set(),
            Token::Show => self.parse_show(),
            Token::Move => self.parse_move(),
            Token::If => self.parse_if(),
            Token::Repeat => self.parse_repeat(),
            Token::While => self.parse_while(),

            token => Err(format!(
                "Unexpected token at start of statement: {:?}",
                token
            )),
        }
    }

    fn parse_set(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let name = match self.current() {
            Token::Identifier(name) => name.clone(),
            _ => return Err("Expected a variable name".to_string()),
        };

        self.advance();
        self.expect(Token::Comma)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Set { name, value })
    }

    fn parse_show(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Show { value })
    }

    fn parse_move(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let direction = match self.current() {
            Token::Up => Direction::Up,
            Token::Down => Direction::Down,
            Token::Left => Direction::Left,
            Token::Right => Direction::Right,
            _ => return Err("Expected a movement direction".to_string()),
        };

        self.advance();
        self.expect(Token::Comma)?;

        let distance = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Move {
            direction,
            distance,
        })
    }

    fn parse_if(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let condition = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let then_branch = self.parse_statements(true)?;

        let else_branch = if matches!(self.current(), Token::Else) {
            self.advance();
            self.parse_statements(true)?
        } else {
            Vec::new()
        };

        self.expect(Token::End)?;

        Ok(Statement::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn parse_repeat(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let count = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_statements(true)?;

        self.expect(Token::End)?;

        Ok(Statement::Repeat { count, body })
    }

    fn parse_while(&mut self) -> Result<Statement, String> {
        self.advance();
        self.expect(Token::LeftParen)?;

        let condition = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_statements(true)?;

        self.expect(Token::End)?;

        Ok(Statement::While { condition, body })
    }

    fn parse_expression(&mut self) -> Result<Expr, String> {
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let left = self.parse_addition()?;

        let operator = match self.current() {
            Token::EqualEqual => Comparison::Equal,
            Token::NotEqual => Comparison::NotEqual,
            Token::Less => Comparison::Less,
            Token::LessEqual => Comparison::LessEqual,
            Token::Greater => Comparison::Greater,
            Token::GreaterEqual => Comparison::GreaterEqual,
            _ => return Ok(left),
        };

        self.advance();

        let right = self.parse_addition()?;

        Ok(Expr::Compare {
            left: Box::new(left),
            operator,
            right: Box::new(right),
        })
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplication()?;

        loop {
            let operator = match self.current() {
                Token::Plus => Operator::Add,
                Token::Minus => Operator::Subtract,
                _ => break,
            };

            self.advance();

            let right = self.parse_multiplication()?;

            left = Expr::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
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
        match self.current() {
            Token::Number(value) => {
                let expression = Expr::Number(*value);
                self.advance();
                Ok(expression)
            }

            Token::String(value) => {
                let expression = Expr::String(value.clone());
                self.advance();
                Ok(expression)
            }

            Token::Identifier(name) => {
                let expression = Expr::Variable(name.clone());
                self.advance();
                Ok(expression)
            }

            Token::LeftParen => {
                self.advance();

                let expression = self.parse_expression()?;

                self.expect(Token::RightParen)?;

                Ok(expression)
            }

            token => Err(format!("Expected an expression, found {:?}", token)),
        }
    }
}
