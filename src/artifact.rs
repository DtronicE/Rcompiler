use std::fmt;

use serde::{Deserialize, Serialize};

use crate::parser::Statement;

pub const ARTIFACT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompiledArtifact {
    pub format_version: u32,
    pub statements: Vec<Statement>,
}

#[derive(Debug)]
pub enum ArtifactError {
    InvalidJson(serde_json::Error),
    UnsupportedVersion { expected: u32, found: u32 },
}

impl fmt::Display for ArtifactError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArtifactError::InvalidJson(error) => {
                write!(formatter, "Invalid compiled artifact: {}", error)
            }
            ArtifactError::UnsupportedVersion { expected, found } => {
                write!(
                    formatter,
                    "Unsupported artifact format version {}. Expected version {}.",
                    found, expected
                )
            }
        }
    }
}

impl std::error::Error for ArtifactError {}

impl CompiledArtifact {
    pub fn new(statements: Vec<Statement>) -> Self {
        Self {
            format_version: ARTIFACT_FORMAT_VERSION,
            statements,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(source: &str) -> Result<Self, ArtifactError> {
        let artifact: Self = serde_json::from_str(source).map_err(ArtifactError::InvalidJson)?;

        if artifact.format_version != ARTIFACT_FORMAT_VERSION {
            return Err(ArtifactError::UnsupportedVersion {
                expected: ARTIFACT_FORMAT_VERSION,
                found: artifact.format_version,
            });
        }

        Ok(artifact)
    }
}
