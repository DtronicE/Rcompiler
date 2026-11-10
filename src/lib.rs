pub mod evaluator;
pub mod lexer;
pub mod parser;
pub mod semantic;

use std::fmt;

use evaluator::GameAction;
use parser::Statement;

#[derive(Debug)]
pub enum CompileError {
    Lexical(String),
    Syntax(String),
    Semantic(Vec<semantic::SemanticError>),
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Lexical(message) => {
                write!(formatter, "Compilation failed:\n{}", message)
            }

            CompileError::Syntax(message) => {
                write!(formatter, "Compilation failed:\n{}", message)
            }

            CompileError::Semantic(errors) => {
                writeln!(formatter, "Compilation failed:")?;

                for (index, error) in errors.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }

                    writeln!(formatter, "{} | {}", error.code, error.category)?;

                    match &error.location {
                        Some(location) => {
                            writeln!(
                                formatter,
                                " --> line {}, column {}",
                                location.line, location.column
                            )?;
                        }
                        None => {
                            writeln!(formatter, " --> source location unavailable")?;
                        }
                    }

                    writeln!(formatter, " error: {}", error.message)?;

                    if !error.suggestion.is_empty() {
                        writeln!(formatter, " help: {}", error.suggestion)?;
                    }
                }

                Ok(())
            }
        }
    }
}

impl std::error::Error for CompileError {}

#[derive(Debug)]
pub enum RunError {
    Compile(CompileError),
    Runtime(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Compile(error) => write!(formatter, "{}", error),

            RunError::Runtime(message) => {
                write!(formatter, "Runtime execution failed:\n{}", message)
            }
        }
    }
}

impl std::error::Error for RunError {}

/// Compiles Sema source into semantically validated statements.
pub fn compile(source: &str) -> Result<Vec<Statement>, CompileError> {
    let tokens = lexer::tokenize(source).map_err(CompileError::Lexical)?;

    let mut parser = parser::Parser::new(&tokens);

    let statements = parser.parse().map_err(CompileError::Syntax)?;

    semantic::analyze(&statements).map_err(CompileError::Semantic)?;

    Ok(statements)
}

/// Compiles and executes Sema source, returning structured execution events.
pub fn run(source: &str) -> Result<Vec<GameAction>, RunError> {
    let statements = compile(source).map_err(RunError::Compile)?;

    evaluator::evaluate(&statements).map_err(RunError::Runtime)
}
