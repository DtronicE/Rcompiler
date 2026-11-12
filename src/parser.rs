use crate::diagnostics::{Diagnostic, DiagnosticSeverity, SourceRange};
use crate::lexer::{SourceLocation, SpannedToken, Token};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LogicalOperator {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
        range: SourceRange,
    },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Statement {
    Located {
        statement: Box<Statement>,
        location: SourceLocation,
        range: SourceRange,
    },
    Import {
        module: String,
    },
    Set {
        name: String,
        name_range: SourceRange,
        value: Expr,
    },
    Const {
        name: String,
        name_range: SourceRange,
        value: Expr,
    },
    SetIndex {
        name: String,
        name_range: SourceRange,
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
        name_range: SourceRange,
        parameters: Vec<String>,
        body: Vec<Statement>,
    },
    FunctionCall {
        name: String,
        arguments: Vec<Expr>,
    },
    Return(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParserError {
    pub code: Box<str>,
    pub category: Box<str>,
    pub message: Box<str>,
    pub suggestion: Box<str>,
    pub location: Box<SourceLocation>,
    pub range: Box<SourceRange>,
    pub source_line: Box<str>,
}

impl ParserError {
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(
            self.code.to_string(),
            self.category.to_string(),
            DiagnosticSeverity::Error,
            self.message.to_string(),
            self.suggestion.to_string(),
            Some((*self.location).clone()),
        )
        .with_range((*self.range).clone())
        .with_source_line(self.source_line.to_string())
    }
}

impl From<&ParserError> for Diagnostic {
    fn from(error: &ParserError) -> Self {
        error.diagnostic()
    }
}

impl std::fmt::Display for ParserError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.diagnostic())
    }
}

impl std::error::Error for ParserError {}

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

    fn token_name(token: &Token) -> &'static str {
        match token {
            Token::LeftParen => "'('",
            Token::RightParen => "')'",
            Token::LeftBracket => "'['",
            Token::RightBracket => "']'",
            Token::Comma => "','",
            Token::Dot => "'.'",
            Token::Set => "'set'",
            Token::Const => "'const'",
            Token::Show => "'show'",
            Token::Move => "'move'",
            Token::If => "'if'",
            Token::Else => "'else'",
            Token::End => "'end'",
            Token::Repeat => "'repeat'",
            Token::While => "'while'",
            Token::Define => "'define'",
            Token::Return => "'return'",
            Token::Import => "'import'",
            Token::Plus => "'+'",
            Token::Minus => "'-'",
            Token::Multiply => "'*'",
            Token::Divide => "'/'",
            Token::EqualEqual => "'=='",
            Token::NotEqual => "'!='",
            Token::Less => "'<'",
            Token::Greater => "'>'",
            Token::LessEqual => "'<='",
            Token::GreaterEqual => "'>='",
            Token::And => "'and'",
            Token::Or => "'or'",
            Token::Not => "'not'",
            Token::True => "'true'",
            Token::False => "'false'",
            Token::Identifier(_) => "identifier",
            Token::Number(_) => "number",
            Token::String(_) => "string",
            Token::Eof => "end of input",
            _ => "token",
        }
    }

    fn error(
        &self,
        code: &str,
        message: &str,
        suggestion: &str,
        location: &SourceLocation,
    ) -> ParserError {
        let matching_token = self.tokens.iter().find(|token| &token.location == location);

        let source_line = matching_token
            .map(|token| token.source_line.clone().into_boxed_str())
            .unwrap_or_default();

        let range = matching_token
            .map(|token| token.range.clone())
            .unwrap_or_else(|| SourceRange {
                start: location.clone(),
                end: location.clone(),
            });

        ParserError {
            code: code.into(),
            category: "SYNTAX".into(),
            message: message.into(),
            suggestion: suggestion.into(),
            location: Box::new(location.clone()),
            range: Box::new(range),
            source_line,
        }
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParserError> {
        if self.check(&expected) {
            self.advance();
            return Ok(());
        }

        let current = self.current();
        let location = current.location.clone();

        let (code, suggestion) = match expected {
            Token::RightParen => ("PAR002", "Add ')' to close this expression or statement."),
            Token::RightBracket => ("PAR003", "Add ']' to close this array or index."),
            Token::Comma => ("PAR004", "Add a comma ',' between the arguments."),
            Token::End => ("PAR008", "Add 'end' to close this block."),
            _ => ("PAR001", "Check the syntax and add the expected token."),
        };

        Err(self.error(
            code,
            &format!(
                "Expected {}, found {}.",
                Self::token_name(&expected),
                Self::token_name(&current.token)
            ),
            suggestion,
            &location,
        ))
    }

    fn expected_expression_error(&self) -> ParserError {
        let current = self.current();
        self.error(
            "PAR009",
            &format!(
                "Expected an expression, found {}.",
                Self::token_name(&current.token)
            ),
            "Provide a number, string, boolean, variable, array, function call, or parenthesized expression.",
            &current.location,
        )
    }

    fn trailing_comma_error(&self) -> ParserError {
        let current = self.current();
        self.error(
            "PAR010",
            "A trailing comma is not allowed here.",
            "Remove the trailing comma or provide another item after it.",
            &current.location,
        )
    }

    fn located(&self, expression: Expr, location: SourceLocation, range: SourceRange) -> Expr {
        Expr::Located {
            expression: Box::new(expression),
            location,
            range,
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Statement>, String> {
        self.parse_diagnostics().map_err(|error| error.to_string())
    }

    pub fn parse_diagnostics(&mut self) -> Result<Vec<Statement>, ParserError> {
        self.parse_block(false)
    }

    fn parse_block(&mut self, stop_at_end: bool) -> Result<Vec<Statement>, ParserError> {
        let mut statements = Vec::new();

        while !self.check(&Token::Eof) {
            if stop_at_end && (self.check(&Token::End) || self.check(&Token::Else)) {
                break;
            }

            let statement = self.parse_statement()?;
            statements.push(statement);
        }

        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, ParserError> {
        let location = self.current().location.clone();
        let range = self.current().range.clone();

        let statement = match &self.current().token {
            Token::Import => self.parse_import()?,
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
                return Err(self.error(
                    "PAR001",
                    &format!(
                        "Unexpected {} where a statement was expected.",
                        Self::token_name(token)
                    ),
                    "Start a statement with import, set, const, show, move, if, repeat, while, define, return, or a function call.",
                    &location,
                ));
            }
        };

        Ok(Statement::Located {
            statement: Box::new(statement),
            location,
            range,
        })
    }

    fn parse_import(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Import)?;

        let location = self.current().location.clone();

        let module = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(self.error(
                    "PAR005",
                    &format!(
                        "Expected a module name after import, found {}.",
                        Self::token_name(&token)
                    ),
                    "Write an import followed by a module name, for example: import math.",
                    &location,
                ));
            }
        };

        Ok(Statement::Import { module })
    }

    fn parse_set(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Set)?;
        self.expect(Token::LeftParen)?;

        let name_location = self.current().location.clone();
        let name_range = self.current().range.clone();

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(self.error(
                    "PAR005",
                    &format!(
                        "Expected a variable name, found {}.",
                        Self::token_name(&token)
                    ),
                    "Use a valid identifier as the first argument to set.",
                    &name_location,
                ));
            }
        };

        if self.check(&Token::LeftBracket) {
            self.advance();

            let index = self.parse_expression()?;

            self.expect(Token::RightBracket)?;
            self.expect(Token::Comma)?;

            let value = self.parse_expression()?;

            self.expect(Token::RightParen)?;

            return Ok(Statement::SetIndex {
                name,
                name_range,
                index,
                value,
            });
        }

        self.expect(Token::Comma)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Set {
            name,
            name_range,
            value,
        })
    }

    fn parse_const(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Const)?;
        self.expect(Token::LeftParen)?;

        let name_location = self.current().location.clone();
        let name_range = self.current().range.clone();

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(self.error(
                    "PAR005",
                    &format!(
                        "Expected a constant name, found {}.",
                        Self::token_name(&token)
                    ),
                    "Provide a valid identifier as the first argument to const.",
                    &name_location,
                ));
            }
        };

        let valid_name = name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');

        if !valid_name {
            return Err(self.error(
                "PAR006",
                &format!("Invalid constant name '{}'.", name),
                "Constants must start with an uppercase letter and contain only uppercase letters, numbers, and underscores.",
                &name_location,
            ));
        }

        self.expect(Token::Comma)?;

        let value = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Const {
            name,
            name_range,
            value,
        })
    }

    fn parse_show(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Show)?;
        self.expect(Token::LeftParen)?;

        let expression = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Show(expression))
    }

    fn parse_move(&mut self) -> Result<Statement, ParserError> {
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

    fn parse_if(&mut self) -> Result<Statement, ParserError> {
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

    fn parse_repeat(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Repeat)?;
        self.expect(Token::LeftParen)?;

        let count = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::Repeat { count, body })
    }

    fn parse_while(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::While)?;
        self.expect(Token::LeftParen)?;

        let condition = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::While { condition, body })
    }

    fn parse_function_definition(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Define)?;
        self.expect(Token::LeftParen)?;

        let name_location = self.current().location.clone();
        let name_range = self.current().range.clone();

        let name = match self.advance().token {
            Token::Identifier(name) => name,
            token => {
                return Err(self.error(
                    "PAR005",
                    &format!(
                        "Expected a function name, found {}.",
                        Self::token_name(&token)
                    ),
                    "Provide a valid function identifier.",
                    &name_location,
                ));
            }
        };

        let mut parameters = Vec::new();

        while self.check(&Token::Comma) {
            self.advance();

            if self.check(&Token::RightParen) {
                return Err(self.trailing_comma_error());
            }

            let parameter_location = self.current().location.clone();

            let parameter = match self.advance().token {
                Token::Identifier(parameter) => parameter,
                token => {
                    return Err(self.error(
                        "PAR005",
                        &format!(
                            "Expected a parameter name, found {}.",
                            Self::token_name(&token)
                        ),
                        "Use a valid identifier for each function parameter.",
                        &parameter_location,
                    ));
                }
            };

            if parameters.contains(&parameter) {
                return Err(self.error(
                    "PAR007",
                    &format!(
                        "Duplicate parameter '{}' in function '{}'.",
                        parameter, name
                    ),
                    "Give every function parameter a unique name.",
                    &parameter_location,
                ));
            }

            parameters.push(parameter);
        }

        self.expect(Token::RightParen)?;

        let body = self.parse_block(true)?;

        self.expect(Token::End)?;

        Ok(Statement::FunctionDefinition {
            name,
            name_range,
            parameters,
            body,
        })
    }

    fn parse_call_arguments(&mut self) -> Result<Vec<Expr>, ParserError> {
        self.expect(Token::LeftParen)?;

        let mut arguments = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                arguments.push(self.parse_expression()?);

                if self.check(&Token::Comma) {
                    self.advance();
                    if self.check(&Token::RightParen) {
                        return Err(self.trailing_comma_error());
                    }
                } else {
                    break;
                }
            }
        }

        self.expect(Token::RightParen)?;

        Ok(arguments)
    }

    fn parse_function_call(&mut self) -> Result<Statement, ParserError> {
        let first_name = match self.advance().token {
            Token::Identifier(name) => name,
            _ => unreachable!(),
        };

        let name = if self.check(&Token::Dot) {
            self.advance();

            let function_location = self.current().location.clone();

            let function_name = match self.advance().token {
                Token::Identifier(name) => name,
                token => {
                    return Err(self.error(
                        "PAR001",
                        &format!(
                            "Expected a function name after '.', found {}.",
                            Self::token_name(&token)
                        ),
                        "Use module.function(arguments) to call an imported module function.",
                        &function_location,
                    ));
                }
            };

            format!("{}.{}", first_name, function_name)
        } else {
            first_name
        };

        let arguments = self.parse_call_arguments()?;

        Ok(Statement::FunctionCall { name, arguments })
    }

    fn parse_return(&mut self) -> Result<Statement, ParserError> {
        self.expect(Token::Return)?;
        self.expect(Token::LeftParen)?;

        let expression = self.parse_expression()?;

        self.expect(Token::RightParen)?;

        Ok(Statement::Return(expression))
    }

    fn parse_expression(&mut self) -> Result<Expr, ParserError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, ParserError> {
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

    fn parse_and(&mut self) -> Result<Expr, ParserError> {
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

    fn parse_comparison(&mut self) -> Result<Expr, ParserError> {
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

    fn parse_addition(&mut self) -> Result<Expr, ParserError> {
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

    fn parse_multiplication(&mut self) -> Result<Expr, ParserError> {
        let mut expression = self.parse_unary()?;

        loop {
            let operator = match &self.current().token {
                Token::Multiply => Operator::Multiply,
                Token::Divide => Operator::Divide,
                _ => break,
            };

            let location = self.current().location.clone();
            let range = self.current().range.clone();

            self.advance();

            let right = self.parse_unary()?;

            expression = self.located(
                Expr::Binary {
                    left: Box::new(expression),
                    operator,
                    right: Box::new(right),
                },
                location,
                range,
            );
        }

        Ok(expression)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParserError> {
        if self.check(&Token::Not) {
            self.advance();

            return Ok(Expr::Not(Box::new(self.parse_unary()?)));
        }

        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, ParserError> {
        if self.check(&Token::RightParen)
            || self.check(&Token::RightBracket)
            || self.check(&Token::Comma)
            || self.check(&Token::Eof)
        {
            return Err(self.expected_expression_error());
        }

        let spanned = self.advance();
        let location = spanned.location.clone();
        let range = spanned.range.clone();

        let expression = match spanned.token {
            Token::Number(number) => Expr::Number(number),
            Token::String(string) => Expr::String(string),
            Token::True => Expr::Boolean(true),
            Token::False => Expr::Boolean(false),

            Token::Identifier(name) => {
                let mut expression = if self.check(&Token::Dot) {
                    self.advance();

                    let function_location = self.current().location.clone();

                    let function_name = match self.advance().token {
                        Token::Identifier(function_name) => function_name,
                        token => {
                            return Err(self.error(
                                "PAR001",
                                &format!(
                                    "Expected a function name after '.', found {}.",
                                    Self::token_name(&token)
                                ),
                                "Use module.function(arguments) to call an imported module function.",
                                &function_location,
                            ));
                        }
                    };

                    let qualified_name = format!("{}.{}", name, function_name);
                    let arguments = self.parse_call_arguments()?;

                    Expr::FunctionCall {
                        name: qualified_name,
                        arguments,
                    }
                } else if self.check(&Token::LeftParen) {
                    let arguments = self.parse_call_arguments()?;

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
                            if self.check(&Token::RightBracket) {
                                return Err(self.trailing_comma_error());
                            }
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
                return Err(self.error(
                    "PAR009",
                    &format!("Expected an expression, found {}.", Self::token_name(&token)),
                    "Provide a number, string, boolean, variable, array, function call, or parenthesized expression.",
                    &location,
                ));
            }
        };

        Ok(self.located(expression, location, range))
    }
}

pub fn parse_with_diagnostics(tokens: &[SpannedToken]) -> Result<Vec<Statement>, ParserError> {
    let mut parser = Parser::new(tokens);
    parser.parse_diagnostics()
}
