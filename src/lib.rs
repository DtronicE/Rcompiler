pub mod artifact;
pub mod breakpoint;
pub mod debugger;
pub mod diagnostics;
pub mod evaluator;
pub mod event_category;
pub mod lexer;
pub mod live_debugger;
pub mod module_loader;
pub mod parser;
pub mod playback;
pub mod runtime_session;
pub mod semantic;
pub mod snapshot;
pub mod studio_protocol;
pub mod trace;
pub mod visualization;

use std::fmt;
use std::path::{Path, PathBuf};

use diagnostics::Diagnostic;
use evaluator::GameAction;
use parser::Statement;

pub use breakpoint::{
    Breakpoint, BreakpointGroupInfo, BreakpointHit, BreakpointHitKind, BreakpointId,
    BreakpointInfo, BreakpointSet, DEFAULT_BREAKPOINT_GROUP, ValueComparison,
};
pub use debugger::DebuggerSession;
pub use event_category::ExecutionEventCategory;
pub use live_debugger::LiveDebuggerSession;
pub use playback::{PlaybackStatus, TracePlayback};
pub use runtime_session::{ExecutionFrame, RuntimeFrameKind, RuntimeSession, RuntimeSessionStatus};
pub use snapshot::{ExecutionScope, RuntimeSnapshot};
pub use trace::{ExecutionEvent, ExecutionTrace, evaluate_with_trace};

#[derive(Debug)]
pub enum CompileDiagnosticError {
    Lexical(lexer::LexicalError),
    Syntax(parser::ParserError),
    LexicalFile {
        path: PathBuf,
        error: lexer::LexicalError,
    },
    SyntaxFile {
        path: PathBuf,
        error: parser::ParserError,
    },
    Semantic(Vec<semantic::SemanticError>),
    Module(String),
}

impl fmt::Display for CompileDiagnosticError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "Compilation failed:")?;

        match self {
            CompileDiagnosticError::Lexical(error) => write!(formatter, "{}", error),
            CompileDiagnosticError::Syntax(error) => write!(formatter, "{}", error),

            CompileDiagnosticError::LexicalFile { path, error } => {
                writeln!(formatter, "File: {}", path.display())?;
                write!(formatter, "{}", error)
            }

            CompileDiagnosticError::SyntaxFile { path, error } => {
                writeln!(formatter, "File: {}", path.display())?;
                write!(formatter, "{}", error)
            }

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
        CompileDiagnosticError::LexicalFile { path, error } => {
            CompileError::Lexical(format!("{}:\n{}", path.display(), error))
        }
        CompileDiagnosticError::SyntaxFile { path, error } => {
            CompileError::Syntax(format!("{}:\n{}", path.display(), error))
        }
        CompileDiagnosticError::Semantic(errors) => CompileError::Semantic(errors),
        CompileDiagnosticError::Module(message) => CompileError::Module(message),
    })
}

/// Loads imported modules and compiles the combined program.
pub fn compile_file_with_diagnostics(
    path: impl AsRef<Path>,
) -> Result<Vec<Statement>, CompileDiagnosticError> {
    let loaded = module_loader::load_file_with_diagnostics(path).map_err(|error| match error {
        module_loader::ModuleLoadError::Lexical { path, error } => {
            CompileDiagnosticError::LexicalFile { path, error }
        }

        module_loader::ModuleLoadError::Syntax { path, error } => {
            CompileDiagnosticError::SyntaxFile { path, error }
        }

        module_loader::ModuleLoadError::Module(message) => CompileDiagnosticError::Module(message),
    })?;

    semantic::analyze_with_named_source_groups(&loaded.imports, &loaded.semantic_groups)
        .map_err(CompileDiagnosticError::Semantic)?;

    Ok(loaded.statements)
}

/// Loads imported modules using the String-based error API.
pub fn compile_file(path: impl AsRef<Path>) -> Result<Vec<Statement>, CompileError> {
    compile_file_with_diagnostics(path).map_err(|error| match error {
        CompileDiagnosticError::Lexical(error) => CompileError::Lexical(error.to_string()),
        CompileDiagnosticError::Syntax(error) => CompileError::Syntax(error.to_string()),
        CompileDiagnosticError::LexicalFile { path, error } => {
            CompileError::Lexical(format!("{}:\n{}", path.display(), error))
        }
        CompileDiagnosticError::SyntaxFile { path, error } => {
            CompileError::Syntax(format!("{}:\n{}", path.display(), error))
        }
        CompileDiagnosticError::Semantic(errors) => CompileError::Semantic(errors),
        CompileDiagnosticError::Module(message) => CompileError::Module(message),
    })
}

/// Executes compiled statements and returns a structured runtime diagnostic.
pub fn evaluate_with_diagnostics(statements: &[Statement]) -> Result<Vec<GameAction>, Diagnostic> {
    evaluator::evaluate_with_runtime_errors(statements).map_err(|error| error.diagnostic())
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
