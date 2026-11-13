use std::collections::{HashMap, HashSet};

use crate::evaluator::Value;
use crate::lexer::SourceLocation;

/// Identifies the execution scope represented by a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionScope {
    Global,
    Function { name: String },
}

/// A snapshot of the actual runtime state after a statement executes.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeSnapshot {
    /// One-based position in the snapshot history.
    pub sequence: usize,

    /// Number of runtime events emitted before this snapshot was captured.
    ///
    /// This allows the execution trace to place the snapshot at the
    /// correct position relative to runtime events.
    pub after_event_sequence: usize,

    /// Variable names and their values at this execution point.
    pub variables: HashMap<String, Value>,

    /// Names of variables declared as constants.
    pub constants: HashSet<String>,

    /// Scope in which this state was captured.
    pub scope: ExecutionScope,

    /// Source location of the statement that produced this snapshot.
    pub location: Option<SourceLocation>,
}
