use crate::breakpoint::{BreakpointHit, BreakpointSet};
use crate::snapshot::RuntimeSnapshot;
use crate::trace::{ExecutionTrace, TimelineItem};

/// Current playback status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatus {
    Paused,
    Playing,
    Finished,
}

/// Controls navigation through an immutable execution trace.
#[derive(Debug, Clone)]
pub struct TracePlayback {
    position: Option<usize>,
    status: PlaybackStatus,
}

impl Default for TracePlayback {
    fn default() -> Self {
        Self::new()
    }
}

impl TracePlayback {
    /// Creates a playback controller before execution history is selected.
    pub fn new() -> Self {
        Self {
            position: None,
            status: PlaybackStatus::Paused,
        }
    }

    /// Returns the current playback status.
    pub fn status(&self) -> PlaybackStatus {
        self.status
    }

    /// Returns the selected zero-based timeline position.
    pub fn position(&self) -> Option<usize> {
        self.position
    }

    /// Starts playback if the trace contains entries.
    pub fn play(&mut self, trace: &ExecutionTrace) {
        if trace.timeline_len() == 0 {
            self.position = None;
            self.status = PlaybackStatus::Finished;
            return;
        }

        if self.position.is_none() {
            self.position = Some(0);
        }

        if self.status != PlaybackStatus::Finished {
            self.status = PlaybackStatus::Playing;
        }
    }

    /// Pauses playback without changing the current position.
    pub fn pause(&mut self) {
        if self.status == PlaybackStatus::Playing {
            self.status = PlaybackStatus::Paused;
        }
    }

    /// Advances by one timeline entry.
    ///
    /// Returns the new position, or `None` if no further entry exists.
    pub fn step_forward(&mut self, trace: &ExecutionTrace) -> Option<usize> {
        if trace.timeline_len() == 0 {
            self.position = None;
            self.status = PlaybackStatus::Finished;
            return None;
        }

        let next_position = match self.position {
            Some(position) => trace.next_position(position),
            None => Some(0),
        };

        match next_position {
            Some(position) => {
                self.position = Some(position);

                if position + 1 == trace.timeline_len() {
                    self.status = PlaybackStatus::Finished;
                }

                Some(position)
            }
            None => {
                self.status = PlaybackStatus::Finished;
                None
            }
        }
    }

    /// Moves back by one timeline entry.
    ///
    /// Moving backward from the final entry resumes in the paused state.
    pub fn step_backward(&mut self, trace: &ExecutionTrace) -> Option<usize> {
        let position = self.position?;

        let previous_position = trace.previous_position(position)?;

        self.position = Some(previous_position);
        self.status = PlaybackStatus::Paused;

        Some(previous_position)
    }

    /// Moves to the next breakpoint in the recorded execution trace.
    ///
    /// The search begins strictly after the current position. If playback
    /// has no current position, searching begins at the start of the trace.
    ///
    /// When a breakpoint is found, playback moves to its timeline position
    /// and pauses. If no breakpoint is found, the current position is
    /// preserved and playback remains paused.
    ///
    /// Returns the matching zero-based timeline position, or `None`.
    pub fn continue_to_breakpoint(
        &mut self,
        trace: &ExecutionTrace,
        breakpoints: &BreakpointSet,
    ) -> Option<usize> {
        let next_position = breakpoints.next_position_after(trace, self.position);

        self.status = PlaybackStatus::Paused;

        if let Some(position) = next_position {
            self.position = Some(position);
            Some(position)
        } else {
            None
        }
    }

    /// Returns all breakpoint hits at the current timeline position.
    ///
    /// Multiple configured breakpoints can match the same entry.
    /// This method does not change playback position or status.
    ///
    /// Returns an empty vector if playback has no current position or
    /// the current position does not match any configured breakpoint.
    pub fn current_breakpoint_hits(
        &self,
        trace: &ExecutionTrace,
        breakpoints: &BreakpointSet,
    ) -> Vec<BreakpointHit> {
        match self.position {
            Some(position) => breakpoints.hits_at(trace, position),
            None => Vec::new(),
        }
    }

    /// Resets playback to the beginning without changing the trace.
    pub fn restart(&mut self) {
        self.position = None;
        self.status = PlaybackStatus::Paused;
    }

    /// Retrieves the event or snapshot at the current position.
    pub fn current_item<'a>(&self, trace: &'a ExecutionTrace) -> Option<TimelineItem<'a>> {
        trace.item_at(self.position?)
    }

    /// Retrieves the current runtime state when positioned on a snapshot.
    pub fn current_state<'a>(&self, trace: &'a ExecutionTrace) -> Option<&'a RuntimeSnapshot> {
        trace.snapshot_at(self.position?)
    }

    /// Returns whether playback has reached its final entry.
    pub fn is_finished(&self) -> bool {
        self.status == PlaybackStatus::Finished
    }
}
