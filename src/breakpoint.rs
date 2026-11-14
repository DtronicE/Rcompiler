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
    /// Relational comparisons support numbers only.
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
    SourceLine {
        line: usize,
    },
    SourceLocation {
        line: usize,
        column: usize,
    },
    Category {
        category: ExecutionEventCategory,
    },
    VariableValue {
        name: String,
        comparison: ValueComparison,
        value: Value,
    },
}

/// Stable identifier assigned to a configured breakpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BreakpointId(pub u64);

/// Public inspection information for a configured breakpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakpointInfo {
    pub id: BreakpointId,
    pub breakpoint: Breakpoint,
    pub enabled: bool,
}

/// Describes what matched a breakpoint at a particular timeline position.
#[derive(Debug, Clone, PartialEq)]
pub enum BreakpointHitKind {
    Event {
        category: ExecutionEventCategory,
        location: Option<SourceLocation>,
    },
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
    /// Zero-based index in the current breakpoint registration order.
    pub breakpoint_index: usize,

    /// Stable identifier of the configured breakpoint.
    pub breakpoint_id: BreakpointId,

    /// The configured breakpoint rule that matched.
    pub breakpoint: Breakpoint,

    /// Original zero-based position in the execution timeline.
    pub position: usize,

    /// Details about the matching event or runtime snapshot.
    pub kind: BreakpointHitKind,
}

/// Collection of managed breakpoint rules.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakpointSet {
    breakpoints: Vec<Breakpoint>,
    ids: Vec<BreakpointId>,
    enabled: Vec<bool>,
    next_id: u64,
}

impl Default for BreakpointSet {
    fn default() -> Self {
        Self {
            breakpoints: Vec::new(),
            ids: Vec::new(),
            enabled: Vec::new(),
            next_id: 1,
        }
    }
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

impl BreakpointSet {
    /// Creates an empty breakpoint set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a breakpoint unless an identical rule already exists.
    ///
    /// This preserves the original API. Use `add_managed` when the
    /// assigned stable identifier is needed.
    pub fn add(&mut self, breakpoint: Breakpoint) {
        self.add_managed(breakpoint);
    }

    /// Adds a breakpoint and returns its stable identifier.
    ///
    /// If an identical breakpoint already exists, its existing identifier
    /// is returned instead of creating a duplicate.
    pub fn add_managed(&mut self, breakpoint: Breakpoint) -> BreakpointId {
        if let Some(index) = self
            .breakpoints
            .iter()
            .position(|existing| existing == &breakpoint)
        {
            return self.ids[index];
        }

        let id = BreakpointId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("Breakpoint identifier space exhausted");

        self.breakpoints.push(breakpoint);
        self.ids.push(id);
        self.enabled.push(true);

        id
    }

    /// Removes a breakpoint by its rule.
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

        self.remove_at(index);
        true
    }

    /// Removes a breakpoint by its stable identifier.
    ///
    /// Returns true when the identifier was found and removed.
    pub fn remove_by_id(&mut self, id: BreakpointId) -> bool {
        let Some(index) = self.ids.iter().position(|existing| *existing == id) else {
            return false;
        };

        self.remove_at(index);
        true
    }

    fn remove_at(&mut self, index: usize) {
        self.breakpoints.remove(index);
        self.ids.remove(index);
        self.enabled.remove(index);
    }

    /// Removes every breakpoint.
    ///
    /// The identifier counter is preserved so removed identifiers
    /// are not reused.
    pub fn clear(&mut self) {
        self.breakpoints.clear();
        self.ids.clear();
        self.enabled.clear();
    }

    /// Enables or disables a breakpoint by stable identifier.
    ///
    /// Returns false if the identifier does not exist.
    pub fn set_enabled(&mut self, id: BreakpointId, enabled: bool) -> bool {
        let Some(index) = self.ids.iter().position(|existing| *existing == id) else {
            return false;
        };

        self.enabled[index] = enabled;
        true
    }

    /// Enables a breakpoint by stable identifier.
    pub fn enable(&mut self, id: BreakpointId) -> bool {
        self.set_enabled(id, true)
    }

    /// Disables a breakpoint by stable identifier.
    pub fn disable(&mut self, id: BreakpointId) -> bool {
        self.set_enabled(id, false)
    }

    /// Returns whether a breakpoint is enabled.
    ///
    /// Returns None if the identifier does not exist.
    pub fn is_enabled(&self, id: BreakpointId) -> Option<bool> {
        self.ids
            .iter()
            .position(|existing| *existing == id)
            .map(|index| self.enabled[index])
    }

    /// Retrieves inspection information for one breakpoint.
    pub fn get(&self, id: BreakpointId) -> Option<BreakpointInfo> {
        let index = self.ids.iter().position(|existing| *existing == id)?;

        Some(BreakpointInfo {
            id,
            breakpoint: self.breakpoints[index].clone(),
            enabled: self.enabled[index],
        })
    }

    /// Returns inspection information for all configured breakpoints.
    ///
    /// Results retain registration order.
    pub fn entries(&self) -> Vec<BreakpointInfo> {
        self.breakpoints
            .iter()
            .enumerate()
            .map(|(index, breakpoint)| BreakpointInfo {
                id: self.ids[index],
                breakpoint: breakpoint.clone(),
                enabled: self.enabled[index],
            })
            .collect()
    }

    /// Returns whether the set contains no breakpoints.
    pub fn is_empty(&self) -> bool {
        self.breakpoints.is_empty()
    }

    /// Returns the number of configured breakpoints.
    pub fn len(&self) -> usize {
        self.breakpoints.len()
    }

    /// Returns the configured breakpoint rules in registration order.
    pub fn breakpoints(&self) -> &[Breakpoint] {
        &self.breakpoints
    }

    /// Returns whether any enabled breakpoint matches an event.
    pub fn matches_event(&self, event: &ExecutionEvent) -> bool {
        self.breakpoints
            .iter()
            .zip(&self.enabled)
            .any(|(breakpoint, enabled)| *enabled && breakpoint.matches_event(event))
    }

    /// Returns whether any enabled breakpoint matches a snapshot.
    pub fn matches_snapshot(&self, snapshot: &RuntimeSnapshot) -> bool {
        self.breakpoints
            .iter()
            .zip(&self.enabled)
            .any(|(breakpoint, enabled)| *enabled && breakpoint.matches_snapshot(snapshot))
    }

    /// Returns every enabled breakpoint matching one timeline position.
    ///
    /// Multiple breakpoints may match the same event or snapshot.
    /// Results retain breakpoint registration order.
    pub fn hits_at(&self, trace: &ExecutionTrace, position: usize) -> Vec<BreakpointHit> {
        let Some(item) = trace.item_at(position) else {
            return Vec::new();
        };

        match item {
            TimelineItem::Event(event) => self
                .breakpoints
                .iter()
                .enumerate()
                .filter_map(|(index, breakpoint)| {
                    if !self.enabled[index] || !breakpoint.matches_event(event) {
                        return None;
                    }

                    Some(BreakpointHit {
                        breakpoint_index: index,
                        breakpoint_id: self.ids[index],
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
                .filter_map(|(index, breakpoint)| {
                    if !self.enabled[index] {
                        return None;
                    }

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
                        breakpoint_index: index,
                        breakpoint_id: self.ids[index],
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

    /// Returns every enabled breakpoint hit in timeline order.
    pub fn matching_hits(&self, trace: &ExecutionTrace) -> Vec<BreakpointHit> {
        let mut hits = Vec::new();

        for position in 0..trace.timeline_len() {
            hits.extend(self.hits_at(trace, position));
        }

        hits
    }

    /// Returns timeline positions matching at least one enabled breakpoint.
    ///
    /// Each matching timeline position appears only once.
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
