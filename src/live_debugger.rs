use crate::breakpoint::{Breakpoint, BreakpointHit, BreakpointId, BreakpointSet};
use crate::evaluator::{GameAction, RuntimeError, Value};
use crate::lexer::SourceLocation;
use crate::parser::Statement;
use crate::runtime_session::{RuntimeSession, RuntimeSessionStatus};
use crate::snapshot::RuntimeSnapshot;
use crate::trace::{ExecutionEvent, ExecutionTrace, build_timeline};
use std::collections::HashMap;

/// Coordinates live execution with breakpoints and runtime inspection.
#[derive(Debug)]
pub struct LiveDebuggerSession {
    session: RuntimeSession,
    breakpoints: BreakpointSet,
    next_timeline_position: usize,
    current_hits: Vec<BreakpointHit>,
    last_hit_position: Option<usize>,
}

impl LiveDebuggerSession {
    /// Creates a live debugger without executing the program.
    pub fn new(statements: &[Statement]) -> Self {
        Self {
            session: RuntimeSession::new(statements),
            breakpoints: BreakpointSet::new(),
            next_timeline_position: 0,
            current_hits: Vec::new(),
            last_hit_position: None,
        }
    }

    /// Returns the underlying runtime session for read-only inspection.
    pub fn runtime_session(&self) -> &RuntimeSession {
        &self.session
    }

    pub fn breakpoints(&self) -> &BreakpointSet {
        &self.breakpoints
    }

    pub fn breakpoints_mut(&mut self) -> &mut BreakpointSet {
        &mut self.breakpoints
    }

    pub fn status(&self) -> RuntimeSessionStatus {
        self.session.status()
    }

    pub fn is_finished(&self) -> bool {
        self.session.is_finished()
    }

    pub fn variables(&self) -> &HashMap<String, Value> {
        self.session.variables()
    }

    pub fn get_variable(&self, name: &str) -> Option<&Value> {
        self.session.get_variable(name)
    }

    pub fn actions(&self) -> &[GameAction] {
        self.session.actions()
    }

    pub fn snapshots(&self) -> &[RuntimeSnapshot] {
        self.session.snapshots()
    }

    pub fn current_location(&self) -> Option<&SourceLocation> {
        self.session.current_location()
    }

    pub fn error(&self) -> Option<&RuntimeError> {
        self.session.error()
    }

    pub fn steps_executed(&self) -> usize {
        self.session.steps_executed()
    }

    /// Builds an independent trace from the history recorded so far.
    pub fn trace(&self) -> ExecutionTrace {
        let events: Vec<ExecutionEvent> = self
            .session
            .actions()
            .iter()
            .cloned()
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

        let snapshots = self.session.snapshots().to_vec();
        let timeline = build_timeline(&events, &snapshots);

        ExecutionTrace {
            events,
            snapshots,
            timeline,
        }
    }

    /// Executes one runtime step, checking pending and newly produced entries.
    pub fn step(&mut self) -> RuntimeSessionStatus {
        self.current_hits.clear();
        self.last_hit_position = None;

        // A previous runtime step may have produced multiple timeline entries.
        self.check_new_timeline_entries();

        if !self.current_hits.is_empty() {
            return self.session.status();
        }

        if self.session.status().is_terminal() {
            return self.session.status();
        }

        let status = self.session.step();

        self.check_new_timeline_entries();

        status
    }

    /// Continues until the next breakpoint or a terminal execution state.
    pub fn continue_execution(&mut self) -> RuntimeSessionStatus {
        self.current_hits.clear();
        self.last_hit_position = None;

        // Inspect any entries left over from the previous runtime step first.
        self.check_new_timeline_entries();

        if !self.current_hits.is_empty() {
            return self.session.status();
        }

        loop {
            if self.session.status().is_terminal() {
                return self.session.status();
            }

            let status = self.session.step();

            self.check_new_timeline_entries();

            if !self.current_hits.is_empty() {
                return status;
            }

            if status.is_terminal() {
                return status;
            }
        }
    }

    pub fn stop(&mut self) -> RuntimeSessionStatus {
        self.session.stop()
    }

    /// Returns the hits at the most recently encountered timeline position.
    pub fn current_hits(&self) -> &[BreakpointHit] {
        &self.current_hits
    }

    /// Returns the zero-based position of the most recent breakpoint hit.
    pub fn last_hit_position(&self) -> Option<usize> {
        self.last_hit_position
    }

    pub fn add_breakpoint(&mut self, breakpoint: Breakpoint) -> BreakpointId {
        self.breakpoints.add_managed(breakpoint)
    }

    pub fn add_breakpoint_to_group(
        &mut self,
        group: &str,
        breakpoint: Breakpoint,
    ) -> Option<BreakpointId> {
        self.breakpoints.add_managed_to_group(group, breakpoint)
    }

    fn check_new_timeline_entries(&mut self) {
        let trace = self.trace();

        while self.next_timeline_position < trace.timeline_len() {
            let position = self.next_timeline_position;

            // Advance before returning so this position cannot trigger twice.
            self.next_timeline_position += 1;

            let hits = self.breakpoints.hits_at(&trace, position);

            if !hits.is_empty() {
                self.last_hit_position = Some(position);
                self.current_hits = hits;
                return;
            }
        }
    }
}
