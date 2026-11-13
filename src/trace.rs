use crate::evaluator::{self, GameAction, RuntimeError};
use crate::lexer::SourceLocation;
use crate::parser::Statement;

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

/// Ordered execution history for one program run.
#[derive(Debug, Clone, Default)]
pub struct ExecutionTrace {
    pub events: Vec<ExecutionEvent>,
}

impl ExecutionTrace {
    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// Executes a program and returns its ordered execution trace.
///
/// Execution is performed by the existing evaluator. This function does
/// not implement a second execution engine.
pub fn evaluate_with_trace(statements: &[Statement]) -> Result<ExecutionTrace, RuntimeError> {
    let actions = evaluator::evaluate_with_runtime_errors(statements)?;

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

    Ok(ExecutionTrace { events })
}
