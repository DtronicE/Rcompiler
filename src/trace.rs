use crate::evaluator::{self, GameAction, RuntimeError};
use crate::lexer::SourceLocation;
use crate::parser::Statement;
use crate::snapshot::RuntimeSnapshot;

/// One event produced by an actual runtime execution.
#[derive(Debug, Clone)]
pub struct ExecutionEvent {
    /// One-based position in the execution history.
    pub sequence: usize,

    /// The original runtime action, including its location wrapper.
    pub action: GameAction,

    /// Source location of the statement that produced this event.
    pub location: Option<SourceLocation>,
}

/// Ordered execution history and runtime state snapshots for one program run.
#[derive(Debug, Clone, Default)]
pub struct ExecutionTrace {
    /// Ordered runtime events.
    pub events: Vec<ExecutionEvent>,

    /// Runtime state captured during execution.
    pub snapshots: Vec<RuntimeSnapshot>,
}

impl ExecutionTrace {
    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Returns the number of captured runtime snapshots.
    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }
}

/// Executes a program and returns its ordered events and runtime snapshots.
///
/// Both are collected by the existing evaluator during actual execution.
pub fn evaluate_with_trace(statements: &[Statement]) -> Result<ExecutionTrace, RuntimeError> {
    let (actions, snapshots) = evaluator::evaluate_with_runtime_snapshots(statements)?;

    let events = actions
        .into_iter()
        .enumerate()
        .map(|(index, action)| {
            let location = match &action {
                GameAction::Located { location, .. } => Some(location.clone()),
                _ => None,
            };

            ExecutionEvent {
                sequence: index + 1,
                action,
                location,
            }
        })
        .collect();

    Ok(ExecutionTrace { events, snapshots })
}
