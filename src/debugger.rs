use crate::breakpoint::{
    Breakpoint, BreakpointGroupInfo, BreakpointHit, BreakpointId, BreakpointInfo, BreakpointSet,
};
use crate::evaluator::Value;
use crate::event_category::ExecutionEventCategory;
use crate::lexer::SourceLocation;
use crate::playback::{PlaybackStatus, TracePlayback};
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};
use crate::trace::{ExecutionEvent, ExecutionTrace, TimelineItem};

/// Coordinates playback, breakpoint management, and state inspection
/// for one immutable recorded execution trace.
#[derive(Debug)]
pub struct DebuggerSession<'a> {
    trace: &'a ExecutionTrace,
    playback: TracePlayback,
    breakpoints: BreakpointSet,
}

impl<'a> DebuggerSession<'a> {
    /// Creates a debugger session for an existing execution trace.
    pub fn new(trace: &'a ExecutionTrace) -> Self {
        Self {
            trace,
            playback: TracePlayback::new(),
            breakpoints: BreakpointSet::new(),
        }
    }

    /// Returns the execution trace being debugged.
    pub fn trace(&self) -> &'a ExecutionTrace {
        self.trace
    }

    /// Returns the playback controller.
    pub fn playback(&self) -> &TracePlayback {
        &self.playback
    }

    /// Returns mutable access to the playback controller.
    pub fn playback_mut(&mut self) -> &mut TracePlayback {
        &mut self.playback
    }

    /// Returns the breakpoint configuration.
    pub fn breakpoints(&self) -> &BreakpointSet {
        &self.breakpoints
    }

    /// Returns mutable access to the breakpoint configuration.
    pub fn breakpoints_mut(&mut self) -> &mut BreakpointSet {
        &mut self.breakpoints
    }

    /// Returns the current playback status.
    pub fn status(&self) -> PlaybackStatus {
        self.playback.status()
    }

    /// Returns the current zero-based timeline position.
    pub fn position(&self) -> Option<usize> {
        self.playback.position()
    }

    /// Returns whether playback has finished.
    pub fn is_finished(&self) -> bool {
        self.playback.is_finished()
    }

    /// Starts playback.
    pub fn play(&mut self) {
        self.playback.play(self.trace);
    }

    /// Pauses playback.
    pub fn pause(&mut self) {
        self.playback.pause();
    }

    /// Advances one timeline entry.
    pub fn step_forward(&mut self) -> Option<usize> {
        self.playback.step_forward(self.trace)
    }

    /// Moves backward one timeline entry.
    pub fn step_backward(&mut self) -> Option<usize> {
        self.playback.step_backward(self.trace)
    }

    /// Restarts playback from the beginning.
    pub fn restart(&mut self) {
        self.playback.restart();
    }

    /// Returns the current event or snapshot.
    pub fn current_item(&self) -> Option<TimelineItem<'a>> {
        self.playback.current_item(self.trace)
    }

    /// Returns the current runtime event, if positioned on an event.
    pub fn current_event(&self) -> Option<&'a ExecutionEvent> {
        self.trace.event_at(self.position()?)
    }

    /// Returns the current runtime snapshot, if positioned on a snapshot.
    pub fn current_snapshot(&self) -> Option<&'a RuntimeSnapshot> {
        self.trace.snapshot_at(self.position()?)
    }

    /// Returns the current inspectable runtime state.
    pub fn current_state(&self) -> Option<&'a RuntimeSnapshot> {
        self.current_snapshot()
    }

    /// Returns a variable value from the current runtime snapshot.
    pub fn current_variable(&self, name: &str) -> Option<&'a Value> {
        self.current_state()?.get_variable(name)
    }

    /// Returns the execution scope of the current runtime snapshot.
    pub fn current_scope(&self) -> Option<&'a ExecutionScope> {
        Some(&self.current_state()?.scope)
    }

    /// Returns the source location associated with the current item.
    ///
    /// For events, this returns the event's source location.
    /// For snapshots, this returns the snapshot's source location.
    pub fn current_source_location(&self) -> Option<&'a SourceLocation> {
        match self.current_item()? {
            TimelineItem::Event(event) => event.location.as_ref(),
            TimelineItem::Snapshot(snapshot) => snapshot.location.as_ref(),
        }
    }

    /// Adds a breakpoint to the default group.
    pub fn add_breakpoint(&mut self, breakpoint: Breakpoint) -> BreakpointId {
        self.breakpoints.add_managed(breakpoint)
    }

    /// Adds a breakpoint to an existing named group.
    ///
    /// Returns None if the group does not exist or the rule cannot be added.
    pub fn add_breakpoint_to_group(
        &mut self,
        group: &str,
        breakpoint: Breakpoint,
    ) -> Option<BreakpointId> {
        self.breakpoints.add_managed_to_group(group, breakpoint)
    }

    /// Removes a breakpoint by its stable identifier.
    pub fn remove_breakpoint(&mut self, id: BreakpointId) -> bool {
        self.breakpoints.remove_by_id(id)
    }

    /// Enables or disables an individual breakpoint.
    pub fn set_breakpoint_enabled(&mut self, id: BreakpointId, enabled: bool) -> bool {
        self.breakpoints.set_enabled(id, enabled)
    }

    /// Returns information about a configured breakpoint.
    pub fn breakpoint(&self, id: BreakpointId) -> Option<BreakpointInfo> {
        self.breakpoints.get(id)
    }

    /// Returns all configured breakpoints.
    pub fn configured_breakpoints(&self) -> Vec<BreakpointInfo> {
        self.breakpoints.entries()
    }

    /// Creates a named breakpoint group.
    pub fn create_breakpoint_group(&mut self, name: impl Into<String>) -> bool {
        self.breakpoints.create_group(name)
    }

    /// Enables or disables a breakpoint group.
    pub fn set_breakpoint_group_enabled(&mut self, name: &str, enabled: bool) -> bool {
        self.breakpoints.set_group_enabled(name, enabled)
    }

    /// Returns information about all breakpoint groups.
    pub fn breakpoint_groups(&self) -> Vec<BreakpointGroupInfo> {
        self.breakpoints.groups()
    }

    /// Returns all breakpoint hits at the current timeline position.
    pub fn current_breakpoint_hits(&self) -> Vec<BreakpointHit> {
        self.playback
            .current_breakpoint_hits(self.trace, &self.breakpoints)
    }

    /// Continues navigation to the next matching breakpoint.
    ///
    /// The search starts strictly after the current position.
    /// Playback pauses when a breakpoint is found.
    pub fn continue_to_breakpoint(&mut self) -> Option<usize> {
        self.playback
            .continue_to_breakpoint(self.trace, &self.breakpoints)
    }

    /// Returns all breakpoint hits in the recorded execution.
    pub fn matching_breakpoint_hits(&self) -> Vec<BreakpointHit> {
        self.breakpoints.matching_hits(self.trace)
    }

    /// Returns original timeline positions matching configured breakpoints.
    pub fn matching_breakpoint_positions(&self) -> Vec<usize> {
        self.breakpoints.matching_positions(self.trace)
    }

    /// Returns breakpoint hits belonging to one group.
    pub fn matching_breakpoint_hits_in_group(&self, group: &str) -> Vec<BreakpointHit> {
        self.breakpoints.matching_hits_in_group(self.trace, group)
    }

    /// Returns matching timeline positions belonging to one group.
    pub fn matching_breakpoint_positions_in_group(&self, group: &str) -> Vec<usize> {
        self.breakpoints
            .matching_positions_in_group(self.trace, group)
    }

    /// Returns timeline positions containing selected event categories.
    ///
    /// All original snapshot positions are retained.
    pub fn filtered_timeline_positions(&self, categories: &[ExecutionEventCategory]) -> Vec<usize> {
        self.trace.filtered_timeline_positions(categories)
    }
}
