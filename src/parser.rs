use crate::lexer::{SourceLocation, SpannedToken, Token};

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
    Greater,
    LessEqual,
    GreaterEqual,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogicalOperator {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Number(i64),
    String(String),
    Boolean(bool),
    Variable(String),

    Array(Vec<Expr>),

    Index {
        array: Box<Expr>,
        index: Box<Expr>,
    },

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

    Logical {
        left: Box<Expr>,
        operator: LogicalOperator,
        right: Box<Expr>,
    },

    Not(Box<Expr>),

    FunctionCall {
        name: String,
        arguments: Vec<Expr>,
    },

    Located {
        expression: Box<Expr>,
        location: SourceLocation,
    },
}

#[derive(Debug, Clone)]
pub enum Statement {
    Located {
        statement: Box<Statement>,
        location: SourceLocation,
    },

    Set {
        name: String,
        value: Expr,
    },

    Const {
        name: String,
        value: Expr,
    },

    SetIndex {
        name: String,
        index: Expr,
        value: Expr,
    },

    Show(Expr),

    Move {
        direction: Expr,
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

    FunctionDefinition {
        name: String,
        parameters: Vec<String>,
        body: Vec<Statement>,
    },

    FunctionCall {
        name: String,
        arguments: Vec<Expr>,
    },

    Return(Expr),
}

pub struct Parser<'a> {
    tokens: &'a [SpannedToken],
    position: usize,
}

impl<'a> Parser<'a> {
    pub fn new(tokens: &'a [SpannedToken]) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn current(&self) -> &SpannedToken {
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> SpannedToken {
        let token = self.current().clone();

        if self.position < self.tokens.len() - 1 {
            self.position += 1;
        }

        token
    }

    fn check(&self, expected: &Token) -> bool {
        &self.current().token == expected
    }

    fn expect(&mut self, expected: Token) -> Result<(), String> {
        if self.check(&expected) {
            self.advance();
            Ok(())
        } else {
            let location = &self.current().location;

            Err(format!(
                "Expected {:?}, found {:?} at line {}, column {}",
                expected,
                self.current().token,
                location.line,
                location.column
            ))
        }
    }

    fn located(&self, expression: Expr, location: SourceLocation) -> Expr {
        Expr::Located {
            expression: Box::new(expression),
            location,
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Statement>, String> {
        self.parse_block(false)
    }

    fn parse_block(&mut self, stop_at_end: bool) -> Result<Vec<Statement>, String> {
        let mut statements = Vec::new();

        while !self.check(&Token::Eof) {
            if stop_at_end && self.check(&Token::End) {
                break;
            }

            if self.check(&Token::Else) {
                break;
            }

            let statement = self.parse_statement()?;
            statements.push(statement);
        }

        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        let location = self.current().location.clone();

        let statement = match &self.current().token {
            Token::Set => self.parse_set()?,
            Token::Const => self.parse_const()?,
            Token::Show => self.parse_show()?,
            Token::Move => self.parse_move()?,
            Token::If => self.parse_if()?,
            Token::Repeat => self.parse_repeat()?,
            Token::While => self.parse_while()?,
            Token::Define => self.parse_function_definition()?,
            Token::Return => self.parse_return()?,
            Token::Identifier(_) => self.parse_function_call()?,

            token => {
                return Err(format!(
                    "Unexpected token in statement: {:?} at line {}, column {}",
                    token, location.line, location.column
                ));
            }
        };

        Ok(Statement::Located {
            statement: Box::new(statement),
            location,
        })
    }

    fn parse_set(&mut self) -> Result<Statement, String> {
        self.expect(Token::Set)?;
        self.expect(Token::LeftParen)?;

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(format!("Expected variable name, found {:?}", token));
            }
        };

        if self.check(&Token::LeftBracket) {
            self.advance();

            let index = self.parse_expression()?;

            self.expect(Token::RightBracket)?;
            self.expect(Token::Comma)?;

            let value = self.parse_expression()?;

            self.expect(Token::RightParen)?;

            return Ok(Statement::SetIndex { name, index, value });
        }

        self.expect(Token::Comma)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Set { name, value })
    }

    fn parse_const(&mut self) -> Result<Statement, String> {
        self.expect(Token::Const)?;
        self.expect(Token::LeftParen)?;

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(format!("Expected constant name, found {:?}", token));
            }
        };

        let valid_name = name
            .chars()
            .next()
            .map_or(false, |c| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');

        if !valid_name {
            return Err(format!(
                "Invalid constant name '{}'. Constants must start with an uppercase letter and contain only uppercase letters, numbers, and underscores.",
                name
            ));
        }

        self.expect(Token::Comma)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Const { name, value })
    }

    fn parse_show(&mut self) -> Result<Statement, String> {
        self.expect(Token::Show)?;
        self.expect(Token::LeftParen)?;

        let expression = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Show(expression))
    }

    fn parse_move(&mut self) -> Result<Statement, String> {
        self.expect(Token::Move)?;
        self.expect(Token::LeftParen)?;

        let direction = self.parse_expression()?;

        self.expect(Token::Comma)?;

        let distance = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Move {
            direction,
            distance,
        })
    }

    fn parse_if(&mut self) -> Result<Statement, String> {
        self.expect(Token::If)?;
        self.expect(Token::LeftParen)?;

        let condition = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let then_branch = self.parse_block(true)?;

        let else_branch = if self.check(&Token::Else) {
            self.advance();
            self.parse_block(true)?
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
        self.expect(Token::Repeat)?;
        self.expect(Token::LeftParen)?;

        let count = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::Repeat { count, body })
    }

    fn parse_while(&mut self) -> Result<Statement, String> {
        self.expect(Token::While)?;
        self.expect(Token::LeftParen)?;

        let condition = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::While { condition, body })
    }

    fn parse_function_definition(&mut self) -> Result<Statement, String> {
        self.expect(Token::Define)?;
        self.expect(Token::LeftParen)?;

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(format!("Expected function name, found {:?}", token));
            }
        };

        let mut parameters = Vec::new();

        while self.check(&Token::Comma) {
            self.advance();

            let parameter = match self.advance().token {
                Token::Identifier(parameter) => parameter,
                token => {
                    return Err(format!("Expected parameter name, found {:?}", token));
                }
            };

            if parameters.contains(&parameter) {
                return Err(format!(
                    "Duplicate parameter '{}' in function '{}'",
                    parameter, name
                ));
            }

            parameters.push(parameter);
        }

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::FunctionDefinition {
            name,
            parameters,
            body,
        })
    }

    fn parse_function_call(&mut self) -> Result<Statement, String> {
        let name = match self.advance().token {
            Token::Identifier(name) => name,
            _ => unreachable!(),
        };

        self.expect(Token::LeftParen)?;

        let mut arguments = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                arguments.push(self.parse_expression()?);

                if self.check(&Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        self.expect(Token::RightParen)?;

        Ok(Statement::FunctionCall { name, arguments })
    }

    fn parse_return(&mut self) -> Result<Statement, String> {
        self.expect(Token::Return)?;
        self.expect(Token::LeftParen)?;

        let expression = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Return(expression))
    }

    fn parse_expression(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut expression = self.parse_and()?;

        while self.check(&Token::Or) {
            self.advance();

            let right = self.parse_and()?;

            expression = Expr::Logical {
                left: Box::new(expression),
                operator: LogicalOperator::Or,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut expression = self.parse_comparison()?;

        while self.check(&Token::And) {
            self.advance();

            let right = self.parse_comparison()?;

            expression = Expr::Logical {
                left: Box::new(expression),
                operator: LogicalOperator::And,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut expression = self.parse_addition()?;

        loop {
            let operator = match &self.current().token {
                Token::EqualEqual => Comparison::Equal,
                Token::NotEqual => Comparison::NotEqual,
                Token::Less => Comparison::Less,
                Token::Greater => Comparison::Greater,
                Token::LessEqual => Comparison::LessEqual,
                Token::GreaterEqual => Comparison::GreaterEqual,
                _ => break,
            };

            self.advance();

            let right = self.parse_addition()?;

            expression = Expr::Compare {
                left: Box::new(expression),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let mut expression = self.parse_multiplication()?;

        loop {
            let operator = match &self.current().token {
                Token::Plus => Operator::Add,
                Token::Minus => Operator::Subtract,
                _ => break,
            };

            self.advance();

            let right = self.parse_multiplication()?;

            expression = Expr::Binary {
                left: Box::new(expression),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let mut expression = self.parse_unary()?;

        loop {
            let operator = match &self.current().token {
                Token::Multiply => Operator::Multiply,
                Token::Divide => Operator::Divide,
                _ => break,
            };

            self.advance();

            let right = self.parse_unary()?;

            expression = Expr::Binary {
                left: Box::new(expression),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.check(&Token::Not) {
            self.advance();

            return Ok(Expr::Not(Box::new(self.parse_unary()?)));
        }

        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let spanned = self.advance();
        let location = spanned.location;

        let expression = match spanned.token {
            Token::Number(number) => Expr::Number(number),

            Token::String(string) => Expr::String(string),

            Token::True => Expr::Boolean(true),

            Token::False => Expr::Boolean(false),

            Token::Identifier(name) => {
                let mut expression = if self.check(&Token::LeftParen) {
                    self.advance();

                    let mut arguments = Vec::new();

                    if !self.check(&Token::RightParen) {
                        loop {
                            arguments.push(self.parse_expression()?);

                            if self.check(&Token::Comma) {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }

                    self.expect(Token::RightParen)?;

                    Expr::FunctionCall { name, arguments }
                } else {
                    Expr::Variable(name)
                };

                while self.check(&Token::LeftBracket) {
                    self.advance();

                    let index = self.parse_expression()?;

                    self.expect(Token::RightBracket)?;

                    expression = Expr::Index {
                        array: Box::new(expression),
                        index: Box::new(index),
                    };
                }

                expression
            }

            Token::LeftBracket => {
                let mut elements = Vec::new();

                if !self.check(&Token::RightBracket) {
                    loop {
                        elements.push(self.parse_expression()?);

                        if self.check(&Token::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }

                self.expect(Token::RightBracket)?;

                Expr::Array(elements)
            }

            Token::LeftParen => {
                let expression = self.parse_expression()?;

                self.expect(Token::RightParen)?;

                expression
            }

            token => {
                return Err(format!(
                    "Unexpected token in expression: {:?} at line {}, column {}",
                    token, location.line, location.column
                ));
            }
        };

        Ok(self.located(expression, location))
    }
}
