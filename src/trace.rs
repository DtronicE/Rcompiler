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

/// Identifies an event or snapshot in the unified execution timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineEntryKind {
    Event { event_sequence: usize },
    Snapshot { snapshot_sequence: usize },
}

/// One ordered entry in the unified execution timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    /// One-based position in the unified timeline.
    pub sequence: usize,

    /// The event or snapshot represented by this entry.
    pub kind: TimelineEntryKind,
}

/// Ordered runtime events, state snapshots, and their unified timeline.
#[derive(Debug, Clone, Default)]
pub struct ExecutionTrace {
    /// Ordered runtime events.
    pub events: Vec<ExecutionEvent>,

    /// Runtime state captured during execution.
    pub snapshots: Vec<RuntimeSnapshot>,

    /// Unified ordering of events and snapshots.
    pub timeline: Vec<TimelineEntry>,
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

    /// Returns the number of entries in the unified timeline.
    pub fn timeline_len(&self) -> usize {
        self.timeline.len()
    }
}

/// Builds a unified timeline from events and snapshots.
///
/// A snapshot's `after_event_sequence` identifies the number of events
/// that had already occurred when the evaluator captured it.
///
/// Snapshots sharing the same event position retain their original
/// snapshot sequence.
fn build_timeline(events: &[ExecutionEvent], snapshots: &[RuntimeSnapshot]) -> Vec<TimelineEntry> {
    let mut timeline = Vec::with_capacity(events.len() + snapshots.len());
    let mut snapshot_index = 0;

    for event_count in 0..=events.len() {
        while snapshot_index < snapshots.len()
            && snapshots[snapshot_index].after_event_sequence == event_count
        {
            timeline.push(TimelineEntry {
                sequence: timeline.len() + 1,
                kind: TimelineEntryKind::Snapshot {
                    snapshot_sequence: snapshots[snapshot_index].sequence,
                },
            });

            snapshot_index += 1;
        }

        if event_count < events.len() {
            timeline.push(TimelineEntry {
                sequence: timeline.len() + 1,
                kind: TimelineEntryKind::Event {
                    event_sequence: event_count + 1,
                },
            });
        }
    }

    debug_assert_eq!(
        snapshot_index,
        snapshots.len(),
        "Every runtime snapshot must be placed in the execution timeline"
    );

    timeline
}

/// Executes a program and returns its ordered events, runtime snapshots,
/// and unified execution timeline.
pub fn evaluate_with_trace(statements: &[Statement]) -> Result<ExecutionTrace, RuntimeError> {
    let (actions, snapshots) = evaluator::evaluate_with_runtime_snapshots(statements)?;

    let events: Vec<ExecutionEvent> = actions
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

    let timeline = build_timeline(&events, &snapshots);

    Ok(ExecutionTrace {
        events,
        snapshots,
        timeline,
    })
}
