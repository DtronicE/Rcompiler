use crate::evaluator::Value;
use crate::event_category::ExecutionEventCategory;
use crate::lexer::SourceLocation;
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};
use crate::trace::{ExecutionEvent, ExecutionTrace, TimelineEntryKind, TimelineItem};

/// Comparison operations supported by variable-value breakpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueComparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl ValueComparison {
    /// Compares an actual runtime value with the expected value.
    ///
    /// Equality and inequality support every SEMA value type.
    /// Relational comparisons support numbers only. Incompatible types
    /// return false rather than producing a runtime error.
    pub fn matches(&self, actual: &Value, expected: &Value) -> bool {
        match self {
            ValueComparison::Equal => actual == expected,
            ValueComparison::NotEqual => actual != expected,

            ValueComparison::Less => match (actual, expected) {
                (Value::Number(left), Value::Number(right)) => left < right,
                _ => false,
            },

            ValueComparison::LessEqual => match (actual, expected) {
                (Value::Number(left), Value::Number(right)) => left <= right,
                _ => false,
            },

            ValueComparison::Greater => match (actual, expected) {
                (Value::Number(left), Value::Number(right)) => left > right,
                _ => false,
            },

            ValueComparison::GreaterEqual => match (actual, expected) {
                (Value::Number(left), Value::Number(right)) => left >= right,
                _ => false,
            },
        }
    }
}

/// A condition that can stop navigation through a recorded execution trace.
#[derive(Debug, Clone, PartialEq)]
pub enum Breakpoint {
    /// Matches every event originating from the specified source line.
    SourceLine { line: usize },

    /// Matches events originating from an exact source location.
    SourceLocation { line: usize, column: usize },

    /// Matches events belonging to a runtime event category.
    Category { category: ExecutionEventCategory },

    /// Matches snapshots where a variable satisfies the requested comparison.
    VariableValue {
        name: String,
        comparison: ValueComparison,
        value: Value,
    },
}

/// Describes what matched a breakpoint at a particular timeline position.
#[derive(Debug, Clone, PartialEq)]
pub enum BreakpointHitKind {
    /// An execution event matched a source-line, source-location,
    /// or event-category breakpoint.
    Event {
        category: ExecutionEventCategory,
        location: Option<SourceLocation>,
    },

    /// A runtime snapshot matched a variable-value breakpoint.
    VariableValue {
        name: String,
        comparison: ValueComparison,
        actual: Value,
        expected: Value,
        scope: ExecutionScope,
        location: Option<SourceLocation>,
    },
}

/// Information about one breakpoint matching one timeline position.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakpointHit {
    /// Zero-based index of the breakpoint in its BreakpointSet.
    ///
    /// This index reflects the set's current registration order.
    pub breakpoint_index: usize,

    /// The configured breakpoint rule that matched.
    pub breakpoint: Breakpoint,

    /// Original zero-based position in the execution timeline.
    pub position: usize,

    /// Details about the matching event or runtime snapshot.
    pub kind: BreakpointHitKind,
}

impl Breakpoint {
    /// Returns whether an execution event matches this breakpoint.
    ///
    /// Variable-value breakpoints match snapshots, not events.
    pub fn matches_event(&self, event: &ExecutionEvent) -> bool {
        match self {
            Breakpoint::SourceLine { line } => event
                .location
                .as_ref()
                .is_some_and(|location| location.line == *line),

            Breakpoint::SourceLocation { line, column } => event
                .location
                .as_ref()
                .is_some_and(|location| location.line == *line && location.column == *column),

            Breakpoint::Category { category } => event.category() == *category,

            Breakpoint::VariableValue { .. } => false,
        }
    }

    /// Returns whether a runtime snapshot matches this breakpoint.
    ///
    /// Event-based breakpoints do not match snapshots.
    pub fn matches_snapshot(&self, snapshot: &RuntimeSnapshot) -> bool {
        match self {
            Breakpoint::VariableValue {
                name,
                comparison,
                value,
            } => snapshot
                .get_variable(name)
                .is_some_and(|actual| comparison.matches(actual, value)),

            _ => false,
        }
    }
}

/// Collection of breakpoint rules for a recorded execution trace.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BreakpointSet {
    breakpoints: Vec<Breakpoint>,
}

impl BreakpointSet {
    /// Creates an empty breakpoint set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a breakpoint unless an identical rule already exists.
    pub fn add(&mut self, breakpoint: Breakpoint) {
        if !self.breakpoints.contains(&breakpoint) {
            self.breakpoints.push(breakpoint);
        }
    }

    /// Removes a breakpoint.
    ///
    /// Returns true when the breakpoint was found and removed.
    pub fn remove(&mut self, breakpoint: &Breakpoint) -> bool {
        let Some(index) = self
            .breakpoints
            .iter()
            .position(|existing| existing == breakpoint)
        else {
            return false;
        };

        self.breakpoints.remove(index);
        true
    }

    /// Removes every breakpoint.
    pub fn clear(&mut self) {
        self.breakpoints.clear();
    }

    /// Returns whether the set contains no breakpoints.
    pub fn is_empty(&self) -> bool {
        self.breakpoints.is_empty()
    }

    /// Returns the number of configured breakpoints.
    pub fn len(&self) -> usize {
        self.breakpoints.len()
    }

    /// Returns the configured breakpoint rules.
    pub fn breakpoints(&self) -> &[Breakpoint] {
        &self.breakpoints
    }

    /// Returns whether any configured breakpoint matches an event.
    pub fn matches_event(&self, event: &ExecutionEvent) -> bool {
        self.breakpoints
            .iter()
            .any(|breakpoint| breakpoint.matches_event(event))
    }

    /// Returns whether any configured breakpoint matches a snapshot.
    pub fn matches_snapshot(&self, snapshot: &RuntimeSnapshot) -> bool {
        self.breakpoints
            .iter()
            .any(|breakpoint| breakpoint.matches_snapshot(snapshot))
    }

    /// Returns every breakpoint matching one timeline position.
    ///
    /// Multiple breakpoints may match the same event or snapshot.
    /// Results retain breakpoint registration order.
    ///
    /// Returns an empty vector for an invalid position.
    pub fn hits_at(&self, trace: &ExecutionTrace, position: usize) -> Vec<BreakpointHit> {
        let Some(item) = trace.item_at(position) else {
            return Vec::new();
        };

        match item {
            TimelineItem::Event(event) => self
                .breakpoints
                .iter()
                .enumerate()
                .filter_map(|(breakpoint_index, breakpoint)| {
                    if !breakpoint.matches_event(event) {
                        return None;
                    }

                    Some(BreakpointHit {
                        breakpoint_index,
                        breakpoint: breakpoint.clone(),
                        position,
                        kind: BreakpointHitKind::Event {
                            category: event.category(),
                            location: event.location.clone(),
                        },
                    })
                })
                .collect(),

            TimelineItem::Snapshot(snapshot) => self
                .breakpoints
                .iter()
                .enumerate()
                .filter_map(|(breakpoint_index, breakpoint)| {
                    let Breakpoint::VariableValue {
                        name,
                        comparison,
                        value: expected,
                    } = breakpoint
                    else {
                        return None;
                    };

                    let actual = snapshot.get_variable(name)?;

                    if !comparison.matches(actual, expected) {
                        return None;
                    }

                    Some(BreakpointHit {
                        breakpoint_index,
                        breakpoint: breakpoint.clone(),
                        position,
                        kind: BreakpointHitKind::VariableValue {
                            name: name.clone(),
                            comparison: *comparison,
                            actual: actual.clone(),
                            expected: expected.clone(),
                            scope: snapshot.scope.clone(),
                            location: snapshot.location.clone(),
                        },
                    })
                })
                .collect(),
        }
    }

    /// Returns every breakpoint hit in timeline order.
    ///
    /// When multiple breakpoints match one position, each hit is included
    /// in breakpoint registration order.
    pub fn matching_hits(&self, trace: &ExecutionTrace) -> Vec<BreakpointHit> {
        let mut hits = Vec::new();

        for position in 0..trace.timeline_len() {
            hits.extend(self.hits_at(trace, position));
        }

        hits
    }

    /// Returns original zero-based timeline positions matching breakpoints.
    ///
    /// Event breakpoints are checked against events. Variable-value
    /// breakpoints are checked against snapshots. Multiple matching entries
    /// are preserved in their original timeline order.
    pub fn matching_positions(&self, trace: &ExecutionTrace) -> Vec<usize> {
        trace
            .timeline
            .iter()
            .enumerate()
            .filter_map(|(position, entry)| {
                let matches = match &entry.kind {
                    TimelineEntryKind::Event { event_sequence } => {
                        let event = event_sequence
                            .checked_sub(1)
                            .and_then(|index| trace.events.get(index))?;

                        self.matches_event(event)
                    }

                    TimelineEntryKind::Snapshot { snapshot_sequence } => {
                        let snapshot = snapshot_sequence
                            .checked_sub(1)
                            .and_then(|index| trace.snapshots.get(index))?;

                        self.matches_snapshot(snapshot)
                    }
                };

                matches.then_some(position)
            })
            .collect()
    }

    /// Returns the next matching timeline position.
    ///
    /// When `after_position` is Some, the search begins strictly after
    /// that position. When it is None, the search begins at the start.
    pub fn next_position_after(
        &self,
        trace: &ExecutionTrace,
        after_position: Option<usize>,
    ) -> Option<usize> {
        let start = match after_position {
            Some(position) => position.checked_add(1)?,
            None => 0,
        };

        self.matching_positions(trace)
            .into_iter()
            .find(|position| *position >= start)
    }
}
