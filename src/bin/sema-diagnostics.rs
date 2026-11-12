use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use serde::Serialize;

use rcompiler::diagnostics::{Diagnostic, DiagnosticSeverity, SourceLocation};
use rcompiler::lexer::LexicalError;
use rcompiler::{CompileDiagnosticError, compile_file_with_diagnostics};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticRecord {
    code: String,
    category: String,
    severity: String,
    message: String,
    suggestion: String,
    file: Option<String>,
    location: Option<SourceLocation>,
    source_line: Option<String>,
}

impl From<Diagnostic> for DiagnosticRecord {
    fn from(diagnostic: Diagnostic) -> Self {
        let severity = match diagnostic.severity {
            DiagnosticSeverity::Error => "error",
        };

        Self {
            code: diagnostic.code,
            category: diagnostic.category,
            severity: severity.to_string(),
            message: diagnostic.message,
            suggestion: diagnostic.suggestion,
            file: diagnostic.file,
            location: diagnostic.location,
            source_line: diagnostic.source_line,
        }
    }
}

fn lexical_diagnostic(error: &LexicalError) -> Diagnostic {
    Diagnostic::new(
        error.code.to_string(),
        error.category.to_string(),
        DiagnosticSeverity::Error,
        error.message.to_string(),
        error.suggestion.to_string(),
        Some((*error.location).clone()),
    )
    .with_source_line(error.source_line.to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticResponse {
    success: bool,
    diagnostics: Vec<DiagnosticRecord>,
}

fn collect_diagnostics(error: CompileDiagnosticError) -> Vec<DiagnosticRecord> {
    match error {
        CompileDiagnosticError::Lexical(error) => {
            vec![DiagnosticRecord::from(lexical_diagnostic(&error))]
        }

        CompileDiagnosticError::LexicalFile { path, error } => {
            let diagnostic =
                lexical_diagnostic(&error).with_file(path.to_string_lossy().to_string());

            vec![DiagnosticRecord::from(diagnostic)]
        }

        CompileDiagnosticError::Syntax(error) => {
            vec![DiagnosticRecord::from(Diagnostic::from(&error))]
        }

        CompileDiagnosticError::SyntaxFile { path, error } => {
            let diagnostic = Diagnostic::from(&error).with_file(path.to_string_lossy().to_string());

            vec![DiagnosticRecord::from(diagnostic)]
        }

        CompileDiagnosticError::Semantic(errors) => errors
            .iter()
            .map(|error| DiagnosticRecord::from(error.diagnostic()))
            .collect(),

        CompileDiagnosticError::Module(message) => {
            vec![DiagnosticRecord {
                code: "MOD001".to_string(),
                category: "MODULE".to_string(),
                severity: "error".to_string(),
                message,
                suggestion: "Check the imported module name and its file location.".to_string(),
                file: None,
                location: None,
                source_line: None,
            }]
        }
    }
}

fn print_response(response: &DiagnosticResponse) -> ExitCode {
    match serde_json::to_string(response) {
        Ok(json) => {
            println!("{}", json);

            if response.success {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }

        Err(error) => {
            eprintln!("Could not serialize diagnostics: {}", error);
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);

    let Some(file) = args.next() else {
        let response = DiagnosticResponse {
            success: false,
            diagnostics: vec![DiagnosticRecord {
                code: "CLI001".to_string(),
                category: "CLI".to_string(),
                severity: "error".to_string(),
                message: "No source file was provided.".to_string(),
                suggestion: "Provide a .sm source file.".to_string(),
                file: None,
                location: None,
                source_line: None,
            }],
        };

        return print_response(&response);
    };

    if args.next().is_some() {
        let response = DiagnosticResponse {
            success: false,
            diagnostics: vec![DiagnosticRecord {
                code: "CLI002".to_string(),
                category: "CLI".to_string(),
                severity: "error".to_string(),
                message: "Too many arguments.".to_string(),
                suggestion: "Provide exactly one source file.".to_string(),
                file: None,
                location: None,
                source_line: None,
            }],
        };

        return print_response(&response);
    }

    let path = PathBuf::from(file);

    if path.extension().and_then(|extension| extension.to_str()) != Some("sm") {
        let response = DiagnosticResponse {
            success: false,
            diagnostics: vec![DiagnosticRecord {
                code: "CLI003".to_string(),
                category: "CLI".to_string(),
                severity: "error".to_string(),
                message: "Expected a .sm source file.".to_string(),
                suggestion: "Select a SEMA source file.".to_string(),
                file: None,
                location: None,
                source_line: None,
            }],
        };

        return print_response(&response);
    }

    let response = match compile_file_with_diagnostics(&path) {
        Ok(_) => DiagnosticResponse {
            success: true,
            diagnostics: Vec::new(),
        },

        Err(error) => DiagnosticResponse {
            success: false,
            diagnostics: collect_diagnostics(error),
        },
    };

    print_response(&response)
}
