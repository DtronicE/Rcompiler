use crate::evaluator::{self, GameAction, RuntimeError, Value};
use crate::lexer::SourceLocation;
use crate::parser::Statement;
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};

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

/// A borrowed event or snapshot retrieved from an execution timeline.
#[derive(Debug, Clone, Copy)]
pub enum TimelineItem<'a> {
    Event(&'a ExecutionEvent),
    Snapshot(&'a RuntimeSnapshot),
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
    /// Returns the number of runtime events.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Returns whether the execution produced no runtime events.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Returns the number of captured runtime snapshots.
    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    /// Returns the number of entries in the unified execution timeline.
    pub fn timeline_len(&self) -> usize {
        self.timeline.len()
    }

    /// Retrieves a timeline entry using a zero-based position.
    ///
    /// The entry's own `sequence` field is one-based.
    pub fn timeline_entry_at(&self, position: usize) -> Option<&TimelineEntry> {
        self.timeline.get(position)
    }

    /// Retrieves the event or snapshot at a zero-based timeline position.
    ///
    /// The returned item borrows from this execution trace and does not
    /// clone the event or runtime state.
    pub fn item_at(&self, position: usize) -> Option<TimelineItem<'_>> {
        let entry = self.timeline_entry_at(position)?;

        match entry.kind {
            TimelineEntryKind::Event { event_sequence } => event_sequence
                .checked_sub(1)
                .and_then(|index| self.events.get(index))
                .map(TimelineItem::Event),

            TimelineEntryKind::Snapshot { snapshot_sequence } => snapshot_sequence
                .checked_sub(1)
                .and_then(|index| self.snapshots.get(index))
                .map(TimelineItem::Snapshot),
        }
    }

    /// Retrieves the event at a zero-based timeline position.
    ///
    /// Returns None if the position is invalid or contains a snapshot.
    pub fn event_at(&self, position: usize) -> Option<&ExecutionEvent> {
        match self.item_at(position)? {
            TimelineItem::Event(event) => Some(event),
            TimelineItem::Snapshot(_) => None,
        }
    }

    /// Retrieves the snapshot at a zero-based timeline position.
    ///
    /// Returns None if the position is invalid or contains an event.
    pub fn snapshot_at(&self, position: usize) -> Option<&RuntimeSnapshot> {
        match self.item_at(position)? {
            TimelineItem::Snapshot(snapshot) => Some(snapshot),
            TimelineItem::Event(_) => None,
        }
    }

    /// Retrieves the runtime state snapshot at a timeline position.
    ///
    /// Returns None if the position is invalid or contains an event.
    pub fn state_at(&self, position: usize) -> Option<&RuntimeSnapshot> {
        self.snapshot_at(position)
    }

    /// Retrieves a variable's value at a timeline position.
    ///
    /// Returns None if the position contains an event, the snapshot
    /// does not contain the variable, or the position is invalid.
    pub fn variable_at(&self, position: usize, name: &str) -> Option<&Value> {
        self.state_at(position)?.get_variable(name)
    }

    /// Retrieves the execution scope at a timeline position.
    ///
    /// Returns None if the position contains an event or is invalid.
    pub fn scope_at(&self, position: usize) -> Option<&ExecutionScope> {
        Some(&self.state_at(position)?.scope)
    }

    /// Retrieves the source location at a timeline position.
    ///
    /// Returns None if the position contains an event, is invalid,
    /// or the snapshot has no source location.
    pub fn location_at(&self, position: usize) -> Option<&SourceLocation> {
        self.state_at(position)?.location.as_ref()
    }

    /// Returns the next valid zero-based timeline position.
    ///
    /// Returns None if the current position is invalid or is the last
    /// position in the timeline.
    pub fn next_position(&self, position: usize) -> Option<usize> {
        if position >= self.timeline.len() {
            return None;
        }

        let next = position.checked_add(1)?;

        if next < self.timeline.len() {
            Some(next)
        } else {
            None
        }
    }

    /// Returns the previous valid zero-based timeline position.
    ///
    /// Returns None if the current position is invalid or is the first
    /// position in the timeline.
    pub fn previous_position(&self, position: usize) -> Option<usize> {
        if position >= self.timeline.len() {
            return None;
        }

        position.checked_sub(1)
    }
}

/// Builds a unified timeline from events and snapshots.
///
/// A snapshot's `after_event_sequence` identifies the number of events
/// that had already occurred when the evaluator captured it.
///
/// Snapshots sharing the same event position retain their original
/// snapshot sequence.
pub(crate) fn build_timeline(
    events: &[ExecutionEvent],
    snapshots: &[RuntimeSnapshot],
) -> Vec<TimelineEntry> {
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
