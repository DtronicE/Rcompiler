use crate::event_category::ExecutionEventCategory;
use crate::trace::{ExecutionEvent, ExecutionTrace, TimelineEntryKind};

/// A condition that can stop navigation through a recorded execution trace.
#[derive(Debug, Clone, PartialEq)]
pub enum Breakpoint {
    /// Matches every event originating from the specified source line.
    SourceLine { line: usize },

    /// Matches events originating from an exact source location.
    SourceLocation { line: usize, column: usize },

    /// Matches events belonging to a runtime event category.
    Category { category: ExecutionEventCategory },
}

impl Breakpoint {
    /// Returns whether an execution event matches this breakpoint.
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

    /// Returns original zero-based timeline positions matching breakpoints.
    ///
    /// Snapshot entries are excluded because breakpoints match actual
    /// execution events. Multiple events at the same source location
    /// produce multiple matching positions.
    pub fn matching_positions(&self, trace: &ExecutionTrace) -> Vec<usize> {
        trace
            .timeline
            .iter()
            .enumerate()
            .filter_map(|(position, entry)| {
                let TimelineEntryKind::Event { event_sequence } = &entry.kind else {
                    return None;
                };

                let event = event_sequence
                    .checked_sub(1)
                    .and_then(|index| trace.events.get(index))?;

                self.matches_event(event).then_some(position)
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

        trace
            .timeline
            .iter()
            .enumerate()
            .skip(start)
            .find_map(|(position, entry)| {
                let TimelineEntryKind::Event { event_sequence } = &entry.kind else {
                    return None;
                };

                let event = event_sequence
                    .checked_sub(1)
                    .and_then(|index| trace.events.get(index))?;

                self.matches_event(event).then_some(position)
            })
    }
}
