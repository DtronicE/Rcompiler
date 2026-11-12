use std::fmt;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceLocation {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiagnosticSeverity {
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: String,
    pub category: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub suggestion: String,
    pub file: Option<String>,
    pub location: Option<SourceLocation>,
    pub source_line: Option<String>,
}

impl Diagnostic {
    pub fn new(
        code: impl Into<String>,
        category: impl Into<String>,
        severity: DiagnosticSeverity,
        message: impl Into<String>,
        suggestion: impl Into<String>,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            code: code.into(),
            category: category.into(),
            severity,
            message: message.into(),
            suggestion: suggestion.into(),
            file: None,
            location,
            source_line: None,
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub fn with_source_line(mut self, source_line: impl Into<String>) -> Self {
        self.source_line = Some(source_line.into());
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{} | {}", self.code, self.category)?;

        if let Some(file) = &self.file {
            writeln!(formatter, " --> {}", file)?;
        }

        match &self.location {
            Some(location) => {
                writeln!(
                    formatter,
                    " --> line {}, column {}",
                    location.line, location.column
                )?;

                if let Some(source_line) = &self.source_line {
                    writeln!(formatter, "  |")?;
                    writeln!(formatter, "{:>2} | {}", location.line, source_line)?;
                    writeln!(
                        formatter,
                        "  | {}^",
                        " ".repeat(location.column.saturating_sub(1))
                    )?;
                }
            }
            None => {
                writeln!(formatter, " --> source location unavailable")?;
            }
        }

        let severity = match &self.severity {
            DiagnosticSeverity::Error => "error",
        };

        writeln!(formatter, " {}: {}", severity, self.message)?;

        if !self.suggestion.is_empty() {
            write!(formatter, " help: {}", self.suggestion)?;
        }

        Ok(())
    }
}
