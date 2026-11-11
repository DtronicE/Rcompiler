pub mod diagnostics;
pub mod evaluator;
pub mod lexer;
pub mod parser;
pub mod semantic;

use std::fmt;

use evaluator::GameAction;
use parser::Statement;

#[derive(Debug)]
pub enum CompileDiagnosticError {
    Lexical(lexer::LexicalError),
    Syntax(parser::ParserError),
    Semantic(Vec<semantic::SemanticError>),
}

impl fmt::Display for CompileDiagnosticError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "Compilation failed:")?;

        match self {
            CompileDiagnosticError::Lexical(error) => write!(formatter, "{}", error),
            CompileDiagnosticError::Syntax(error) => write!(formatter, "{}", error),
            CompileDiagnosticError::Semantic(errors) => {
                for (index, error) in errors.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }

                    write!(formatter, "{}", error.diagnostic())?;
                }

                Ok(())
            }
        }
    }
}

impl std::error::Error for CompileDiagnosticError {}

#[derive(Debug)]
pub enum CompileError {
    Lexical(String),
    Syntax(String),
    Semantic(Vec<semantic::SemanticError>),
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Lexical(message) | CompileError::Syntax(message) => {
                write!(formatter, "Compilation failed:\n{}", message)
            }
            CompileError::Semantic(errors) => {
                writeln!(formatter, "Compilation failed:")?;

                for (index, error) in errors.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }

                    write!(formatter, "{}", error.diagnostic())?;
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

/// Compiles Sema source and returns structured diagnostic errors.
pub fn compile_with_diagnostics(source: &str) -> Result<Vec<Statement>, CompileDiagnosticError> {
    let tokens =
        lexer::tokenize_with_diagnostics(source).map_err(CompileDiagnosticError::Lexical)?;

    let statements =
        parser::parse_with_diagnostics(&tokens).map_err(CompileDiagnosticError::Syntax)?;

    semantic::analyze(&statements).map_err(CompileDiagnosticError::Semantic)?;

    Ok(statements)
}

/// Compiles Sema source using the original String-based error API.
pub fn compile(source: &str) -> Result<Vec<Statement>, CompileError> {
    compile_with_diagnostics(source).map_err(|error| match error {
        CompileDiagnosticError::Lexical(error) => CompileError::Lexical(error.to_string()),
        CompileDiagnosticError::Syntax(error) => CompileError::Syntax(error.to_string()),
        CompileDiagnosticError::Semantic(errors) => CompileError::Semantic(errors),
    })
}

/// Compiles and executes Sema source, returning structured execution events.
pub fn run(source: &str) -> Result<Vec<GameAction>, RunError> {
    let statements = compile(source).map_err(RunError::Compile)?;

    evaluator::evaluate(&statements).map_err(RunError::Runtime)
}
