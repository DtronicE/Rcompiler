use std::fmt;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceLocation {
    pub line: usize,
    pub column: usize,
}

/// A source span with an inclusive start and exclusive end position.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceRange {
    pub start: SourceLocation,
    pub end: SourceLocation,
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
    pub range: Option<SourceRange>,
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
            range: None,
            source_line: None,
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub fn with_range(mut self, range: SourceRange) -> Self {
        self.location = Some(range.start.clone());
        self.range = Some(range);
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

                    let start_column = location.column.saturating_sub(1);

                    let marker_width = self
                        .range
                        .as_ref()
                        .filter(|range| range.start.line == range.end.line)
                        .map(|range| range.end.column.saturating_sub(range.start.column).max(1))
                        .unwrap_or(1);

                    writeln!(
                        formatter,
                        "  | {}{}",
                        " ".repeat(start_column),
                        "^".repeat(marker_width)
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
