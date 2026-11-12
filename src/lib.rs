pub mod artifact;
pub mod diagnostics;
pub mod evaluator;
pub mod lexer;
pub mod module_loader;
pub mod parser;
pub mod semantic;

use std::fmt;
use std::path::Path;

use evaluator::GameAction;
use parser::Statement;

#[derive(Debug)]
pub enum CompileDiagnosticError {
    Lexical(lexer::LexicalError),
    Syntax(parser::ParserError),
    Semantic(Vec<semantic::SemanticError>),
    Module(String),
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
            CompileDiagnosticError::Module(message) => write!(formatter, "{}", message),
        }
    }
}

impl std::error::Error for CompileDiagnosticError {}

#[derive(Debug)]
pub enum CompileError {
    Lexical(String),
    Syntax(String),
    Semantic(Vec<semantic::SemanticError>),
    Module(String),
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Lexical(message)
            | CompileError::Syntax(message)
            | CompileError::Module(message) => {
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

    semantic::analyze_with_source(&statements, source).map_err(CompileDiagnosticError::Semantic)?;

    Ok(statements)
}

/// Compiles Sema source using the String-based error API.
pub fn compile(source: &str) -> Result<Vec<Statement>, CompileError> {
    compile_with_diagnostics(source).map_err(|error| match error {
        CompileDiagnosticError::Lexical(error) => CompileError::Lexical(error.to_string()),
        CompileDiagnosticError::Syntax(error) => CompileError::Syntax(error.to_string()),
        CompileDiagnosticError::Semantic(errors) => CompileError::Semantic(errors),
        CompileDiagnosticError::Module(message) => CompileError::Module(message),
    })
}

/// Loads imported modules and compiles the combined program.
pub fn compile_file_with_diagnostics(
    path: impl AsRef<Path>,
) -> Result<Vec<Statement>, CompileDiagnosticError> {
    let loaded = module_loader::load_file_with_diagnostics(path).map_err(|error| match error {
        module_loader::ModuleLoadError::Lexical { error, .. } => {
            CompileDiagnosticError::Lexical(error)
        }
        module_loader::ModuleLoadError::Syntax { error, .. } => {
            CompileDiagnosticError::Syntax(error)
        }
        module_loader::ModuleLoadError::Module(message) => CompileDiagnosticError::Module(message),
    })?;

    semantic::analyze_with_source_groups(&loaded.imports, &loaded.semantic_groups)
        .map_err(CompileDiagnosticError::Semantic)?;

    Ok(loaded.statements)
}

/// Loads imported modules using the String-based error API.
pub fn compile_file(path: impl AsRef<Path>) -> Result<Vec<Statement>, CompileError> {
    compile_file_with_diagnostics(path).map_err(|error| match error {
        CompileDiagnosticError::Lexical(error) => CompileError::Lexical(error.to_string()),
        CompileDiagnosticError::Syntax(error) => CompileError::Syntax(error.to_string()),
        CompileDiagnosticError::Semantic(errors) => CompileError::Semantic(errors),
        CompileDiagnosticError::Module(message) => CompileError::Module(message),
    })
}

/// Compiles and executes Sema source.
pub fn run(source: &str) -> Result<Vec<GameAction>, RunError> {
    let statements = compile(source).map_err(RunError::Compile)?;

    evaluator::evaluate(&statements).map_err(RunError::Runtime)
}

/// Loads, compiles, and executes a Sema file with its imported modules.
pub fn run_file(path: impl AsRef<Path>) -> Result<Vec<GameAction>, RunError> {
    let statements = compile_file(path).map_err(RunError::Compile)?;

    evaluator::evaluate(&statements).map_err(RunError::Runtime)
}
