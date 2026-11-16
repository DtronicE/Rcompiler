use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::diagnostics::SourceLocation;
use crate::evaluator::{GameAction, RuntimeError, Value};
use crate::event_category::ExecutionEventCategory;
use crate::live_debugger::LiveDebuggerSession;
use crate::parser::Direction;
use crate::runtime_session::RuntimeSessionStatus;
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};
use crate::trace::{ExecutionEvent, TimelineEntryKind};

pub const VISUALIZATION_SCHEMA_VERSION: u32 = 1;

/// Complete visualization state exported for external consumers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeVisualizationState {
    pub schema_version: u32,
    pub status: RuntimeStatusDto,
    pub steps_executed: usize,
    pub current_location: Option<SourceLocationDto>,
    pub error: Option<RuntimeErrorDto>,
    pub events: Vec<RuntimeEventDto>,
    pub snapshots: Vec<RuntimeSnapshotDto>,
    pub timeline: Vec<TimelineEntryDto>,
}

/// Runtime execution status exposed to visualization clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeStatusDto {
    Ready,
    Running,
    Paused,
    Completed,
    Stopped,
    Failed,
}

/// Source position in a SEMA source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocationDto {
    pub line: usize,
    pub column: usize,
}

/// Runtime error information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeErrorDto {
    pub message: String,
    pub location: Option<SourceLocationDto>,
}

/// Runtime values represented independently of internal evaluator types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RuntimeValueDto {
    Number(i64),
    String(String),
    Boolean(bool),
    Array(Vec<RuntimeValueDto>),
}

/// Broad category of a runtime event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeEventCategoryDto {
    Variable,
    Output,
    Condition,
    Loop,
    Function,
    World,
}

/// Actual runtime action represented in the external data contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuntimeEventKindDto {
    VariableCreated {
        name: String,
        value: RuntimeValueDto,
    },
    VariableUpdated {
        name: String,
        value: RuntimeValueDto,
    },
    Show {
        value: RuntimeValueDto,
    },
    ConditionEvaluated {
        result: bool,
    },
    Move {
        direction: DirectionDto,
        distance: i64,
    },
    LoopStarted {
        count: i64,
    },
    LoopIteration {
        iteration: i64,
        total: i64,
    },
    LoopEnded {
        completed: bool,
    },
    WhileStarted,
    WhileIteration {
        iteration: i64,
    },
    WhileEnded {
        completed: bool,
    },
    FunctionDefined {
        name: String,
    },
    FunctionCalled {
        name: String,
    },
    FunctionReturned {
        name: String,
        value: RuntimeValueDto,
    },
    FunctionEnded {
        name: String,
    },
}

/// Movement direction exposed to visualization clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectionDto {
    Up,
    Down,
    Left,
    Right,
}

/// One event in the runtime execution history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeEventDto {
    pub sequence: usize,
    pub category: RuntimeEventCategoryDto,
    pub location: Option<SourceLocationDto>,
    pub kind: RuntimeEventKindDto,
}

/// Execution scope represented by a runtime snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExecutionScopeDto {
    Global,
    Function { name: String },
}

/// Runtime state captured at one execution point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeSnapshotDto {
    pub sequence: usize,
    pub after_event_sequence: usize,
    pub variables: BTreeMap<String, RuntimeValueDto>,
    pub constants: BTreeSet<String>,
    pub scope: ExecutionScopeDto,
    pub location: Option<SourceLocationDto>,
}

/// Reference to an event or snapshot in the unified timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TimelineReferenceDto {
    Event { event_sequence: usize },
    Snapshot { snapshot_sequence: usize },
}

/// One entry in the unified execution timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntryDto {
    pub sequence: usize,
    pub reference: TimelineReferenceDto,
}

impl From<&SourceLocation> for SourceLocationDto {
    fn from(location: &SourceLocation) -> Self {
        Self {
            line: location.line,
            column: location.column,
        }
    }
}

impl From<&Value> for RuntimeValueDto {
    fn from(value: &Value) -> Self {
        match value {
            Value::Number(number) => Self::Number(*number),
            Value::String(string) => Self::String(string.clone()),
            Value::Boolean(boolean) => Self::Boolean(*boolean),
            Value::Array(values) => Self::Array(values.iter().map(RuntimeValueDto::from).collect()),
        }
    }
}

impl From<&RuntimeError> for RuntimeErrorDto {
    fn from(error: &RuntimeError) -> Self {
        Self {
            message: error.message.clone(),
            location: error.location.as_ref().map(SourceLocationDto::from),
        }
    }
}

impl From<ExecutionEventCategory> for RuntimeEventCategoryDto {
    fn from(category: ExecutionEventCategory) -> Self {
        match category {
            ExecutionEventCategory::Variable => Self::Variable,
            ExecutionEventCategory::Output => Self::Output,
            ExecutionEventCategory::Condition => Self::Condition,
            ExecutionEventCategory::Loop => Self::Loop,
            ExecutionEventCategory::Function => Self::Function,
            ExecutionEventCategory::World => Self::World,
        }
    }
}

impl From<Direction> for DirectionDto {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Up => Self::Up,
            Direction::Down => Self::Down,
            Direction::Left => Self::Left,
            Direction::Right => Self::Right,
        }
    }
}

impl From<RuntimeSessionStatus> for RuntimeStatusDto {
    fn from(status: RuntimeSessionStatus) -> Self {
        match status {
            RuntimeSessionStatus::Ready => Self::Ready,
            RuntimeSessionStatus::Running => Self::Running,
            RuntimeSessionStatus::Paused => Self::Paused,
            RuntimeSessionStatus::Completed => Self::Completed,
            RuntimeSessionStatus::Stopped => Self::Stopped,
            RuntimeSessionStatus::Failed => Self::Failed,
        }
    }
}

impl From<&ExecutionScope> for ExecutionScopeDto {
    fn from(scope: &ExecutionScope) -> Self {
        match scope {
            ExecutionScope::Global => Self::Global,
            ExecutionScope::Function { name } => Self::Function { name: name.clone() },
        }
    }
}

impl From<&RuntimeSnapshot> for RuntimeSnapshotDto {
    fn from(snapshot: &RuntimeSnapshot) -> Self {
        let variables = snapshot
            .variables
            .iter()
            .map(|(name, value)| (name.clone(), RuntimeValueDto::from(value)))
            .collect();

        Self {
            sequence: snapshot.sequence,
            after_event_sequence: snapshot.after_event_sequence,
            variables,
            constants: snapshot.constants.iter().cloned().collect(),
            scope: ExecutionScopeDto::from(&snapshot.scope),
            location: snapshot.location.as_ref().map(SourceLocationDto::from),
        }
    }
}

impl RuntimeEventDto {
    fn from_execution_event(event: &ExecutionEvent) -> Self {
        Self {
            sequence: event.sequence,
            category: event.category().into(),
            location: event.location.as_ref().map(SourceLocationDto::from),
            kind: RuntimeEventKindDto::from_action(&event.action),
        }
    }
}

impl RuntimeEventKindDto {
    fn from_action(action: &GameAction) -> Self {
        match action {
            GameAction::Located { action, .. } => Self::from_action(action),
            GameAction::VariableCreated { name, value } => Self::VariableCreated {
                name: name.clone(),
                value: RuntimeValueDto::from(value),
            },
            GameAction::VariableUpdated { name, value } => Self::VariableUpdated {
                name: name.clone(),
                value: RuntimeValueDto::from(value),
            },
            GameAction::Show { value } => Self::Show {
                value: RuntimeValueDto::from(value),
            },
            GameAction::ConditionEvaluated { result } => {
                Self::ConditionEvaluated { result: *result }
            }
            GameAction::Move {
                direction,
                distance,
            } => Self::Move {
                direction: direction.clone().into(),
                distance: *distance,
            },
            GameAction::LoopStarted { count } => Self::LoopStarted { count: *count },
            GameAction::LoopIteration { iteration, total } => Self::LoopIteration {
                iteration: *iteration,
                total: *total,
            },
            GameAction::LoopEnded { completed } => Self::LoopEnded {
                completed: *completed,
            },
            GameAction::WhileStarted => Self::WhileStarted,
            GameAction::WhileIteration { iteration } => Self::WhileIteration {
                iteration: *iteration,
            },
            GameAction::WhileEnded { completed } => Self::WhileEnded {
                completed: *completed,
            },
            GameAction::FunctionDefined { name } => Self::FunctionDefined { name: name.clone() },
            GameAction::FunctionCalled { name } => Self::FunctionCalled { name: name.clone() },
            GameAction::FunctionReturned { name, value } => Self::FunctionReturned {
                name: name.clone(),
                value: RuntimeValueDto::from(value),
            },
            GameAction::FunctionEnded { name } => Self::FunctionEnded { name: name.clone() },
        }
    }
}

impl From<&TimelineEntryKind> for TimelineReferenceDto {
    fn from(kind: &TimelineEntryKind) -> Self {
        match kind {
            TimelineEntryKind::Event { event_sequence } => Self::Event {
                event_sequence: *event_sequence,
            },
            TimelineEntryKind::Snapshot { snapshot_sequence } => Self::Snapshot {
                snapshot_sequence: *snapshot_sequence,
            },
        }
    }
}

impl RuntimeVisualizationState {
    /// Builds an external visualization state from the current live debugger.
    pub fn from_live_debugger(session: &LiveDebuggerSession) -> Self {
        let trace = session.trace();

        Self {
            schema_version: VISUALIZATION_SCHEMA_VERSION,
            status: session.status().into(),
            steps_executed: session.steps_executed(),
            current_location: session.current_location().map(SourceLocationDto::from),
            error: session.error().map(RuntimeErrorDto::from),
            events: trace
                .events
                .iter()
                .map(RuntimeEventDto::from_execution_event)
                .collect(),
            snapshots: trace
                .snapshots
                .iter()
                .map(RuntimeSnapshotDto::from)
                .collect(),
            timeline: trace
                .timeline
                .iter()
                .map(|entry| TimelineEntryDto {
                    sequence: entry.sequence,
                    reference: TimelineReferenceDto::from(&entry.kind),
                })
                .collect(),
        }
    }
}
