use std::fmt;

#[derive(Debug, Clone, PartialEq)]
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
    pub location: Option<SourceLocation>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{} | {}", self.code, self.category)?;

        match &self.location {
            Some(location) => {
                writeln!(
                    formatter,
                    " --> Line {}, Column {}",
                    location.line, location.column
                )?;
            }
            None => {
                writeln!(formatter, " --> Source location unavailable")?;
            }
        }

        writeln!(formatter, " error: {}", self.message)?;

        if !self.suggestion.is_empty() {
            write!(formatter, " help: {}", self.suggestion)?;
        }

        Ok(())
    }
}
