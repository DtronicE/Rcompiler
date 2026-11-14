use crate::evaluator::Value;
use crate::event_category::ExecutionEventCategory;
use crate::lexer::SourceLocation;
use crate::snapshot::{ExecutionScope, RuntimeSnapshot};
use crate::trace::{ExecutionEvent, ExecutionTrace, TimelineEntryKind, TimelineItem};

/// Name of the automatically created group used by existing breakpoint APIs.
pub const DEFAULT_BREAKPOINT_GROUP: &str = "Default";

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
    /// Individual enabled state, independent of the group state.
    pub enabled: bool,
    pub group: String,
    /// Whether the breakpoint's group is enabled.
    pub group_enabled: bool,
}

/// Public inspection information for a breakpoint group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakpointGroupInfo {
    pub name: String,
    pub enabled: bool,
    /// Number of configured breakpoints, including individually disabled ones.
    pub breakpoint_count: usize,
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
    /// Name of the group containing this breakpoint.
    pub group: String,
    /// The configured breakpoint rule that matched.
    pub breakpoint: Breakpoint,
    /// Original zero-based position in the execution timeline.
    pub position: usize,
    /// Details about the matching event or runtime snapshot.
    pub kind: BreakpointHitKind,
}

#[derive(Debug, Clone, PartialEq)]
struct BreakpointGroup {
    name: String,
    enabled: bool,
}

/// Collection of managed breakpoint rules and their groups.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakpointSet {
    breakpoints: Vec<Breakpoint>,
    ids: Vec<BreakpointId>,
    enabled: Vec<bool>,
    group_names: Vec<String>,
    groups: Vec<BreakpointGroup>,
    next_id: u64,
}

impl Default for BreakpointSet {
    fn default() -> Self {
        Self {
            breakpoints: Vec::new(),
            ids: Vec::new(),
            enabled: Vec::new(),
            group_names: Vec::new(),
            groups: vec![BreakpointGroup {
                name: DEFAULT_BREAKPOINT_GROUP.to_string(),
                enabled: true,
            }],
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
    /// Creates an empty breakpoint set with the default group.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a named breakpoint group.
    ///
    /// Names are trimmed. Empty names and duplicate names are rejected.
    pub fn create_group(&mut self, name: impl Into<String>) -> bool {
        let name = name.into();
        let name = name.trim();

        if name.is_empty() || self.groups.iter().any(|group| group.name == name) {
            return false;
        }

        self.groups.push(BreakpointGroup {
            name: name.to_string(),
            enabled: true,
        });

        true
    }

    /// Returns information about every group in creation order.
    pub fn groups(&self) -> Vec<BreakpointGroupInfo> {
        self.groups
            .iter()
            .map(|group| BreakpointGroupInfo {
                name: group.name.clone(),
                enabled: group.enabled,
                breakpoint_count: self
                    .group_names
                    .iter()
                    .filter(|name| *name == &group.name)
                    .count(),
            })
            .collect()
    }

    /// Returns whether a group exists.
    pub fn has_group(&self, name: &str) -> bool {
        self.groups.iter().any(|group| group.name == name.trim())
    }

    /// Returns the enabled state of a group.
    ///
    /// Returns None if the group does not exist.
    pub fn is_group_enabled(&self, name: &str) -> Option<bool> {
        self.groups
            .iter()
            .find(|group| group.name == name.trim())
            .map(|group| group.enabled)
    }

    /// Enables or disables a group without changing individual breakpoint states.
    ///
    /// Returns false if the group does not exist.
    pub fn set_group_enabled(&mut self, name: &str, enabled: bool) -> bool {
        let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.name == name.trim())
        else {
            return false;
        };

        group.enabled = enabled;
        true
    }

    /// Enables an entire group.
    pub fn enable_group(&mut self, name: &str) -> bool {
        self.set_group_enabled(name, true)
    }

    /// Disables an entire group.
    pub fn disable_group(&mut self, name: &str) -> bool {
        self.set_group_enabled(name, false)
    }

    /// Adds a breakpoint to the default group.
    ///
    /// This preserves the original API.
    pub fn add(&mut self, breakpoint: Breakpoint) {
        self.add_managed(breakpoint);
    }

    /// Adds a breakpoint to the default group and returns its stable identifier.
    pub fn add_managed(&mut self, breakpoint: Breakpoint) -> BreakpointId {
        self.add_managed_to_group(DEFAULT_BREAKPOINT_GROUP, breakpoint)
            .expect("Default breakpoint group must exist")
    }

    /// Adds a breakpoint to an existing group.
    ///
    /// Returns None if the group does not exist or an identical rule
    /// is already registered in another group.
    ///
    /// Identical rules are not duplicated within the same group.
    pub fn add_managed_to_group(
        &mut self,
        group: &str,
        breakpoint: Breakpoint,
    ) -> Option<BreakpointId> {
        let group = group.trim();

        if group.is_empty() || !self.has_group(group) {
            return None;
        }

        if let Some(index) = self
            .breakpoints
            .iter()
            .position(|existing| existing == &breakpoint)
        {
            return (self.group_names[index] == group).then_some(self.ids[index]);
        }

        let id = BreakpointId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("Breakpoint identifier space exhausted");

        self.breakpoints.push(breakpoint);
        self.ids.push(id);
        self.enabled.push(true);
        self.group_names.push(group.to_string());

        Some(id)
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
        self.group_names.remove(index);
    }

    /// Removes every breakpoint while preserving groups and the ID counter.
    pub fn clear(&mut self) {
        self.breakpoints.clear();
        self.ids.clear();
        self.enabled.clear();
        self.group_names.clear();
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

    /// Returns the individual enabled state of a breakpoint.
    ///
    /// This does not include the group enabled state.
    pub fn is_enabled(&self, id: BreakpointId) -> Option<bool> {
        self.ids
            .iter()
            .position(|existing| *existing == id)
            .map(|index| self.enabled[index])
    }

    /// Returns whether a breakpoint is effectively enabled.
    ///
    /// Both its individual state and its group state must be enabled.
    pub fn is_effectively_enabled(&self, id: BreakpointId) -> Option<bool> {
        let index = self.ids.iter().position(|existing| *existing == id)?;
        let group_enabled = self.group_enabled_at(index)?;

        Some(self.enabled[index] && group_enabled)
    }

    fn group_enabled_at(&self, index: usize) -> Option<bool> {
        let name = self.group_names.get(index)?;
        self.is_group_enabled(name)
    }

    fn info_at(&self, index: usize) -> Option<BreakpointInfo> {
        Some(BreakpointInfo {
            id: *self.ids.get(index)?,
            breakpoint: self.breakpoints.get(index)?.clone(),
            enabled: *self.enabled.get(index)?,
            group: self.group_names.get(index)?.clone(),
            group_enabled: self.group_enabled_at(index)?,
        })
    }

    /// Retrieves inspection information for one breakpoint.
    pub fn get(&self, id: BreakpointId) -> Option<BreakpointInfo> {
        let index = self.ids.iter().position(|existing| *existing == id)?;
        self.info_at(index)
    }

    /// Returns inspection information for all configured breakpoints.
    ///
    /// Results retain registration order.
    pub fn entries(&self) -> Vec<BreakpointInfo> {
        (0..self.breakpoints.len())
            .filter_map(|index| self.info_at(index))
            .collect()
    }

    /// Returns inspection information for breakpoints in one group.
    ///
    /// Results retain registration order.
    pub fn entries_in_group(&self, group: &str) -> Vec<BreakpointInfo> {
        let group = group.trim();

        (0..self.breakpoints.len())
            .filter(|index| self.group_names[*index] == group)
            .filter_map(|index| self.info_at(index))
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

    fn is_effectively_enabled_at(&self, index: usize) -> bool {
        self.enabled.get(index).copied().unwrap_or(false)
            && self.group_enabled_at(index).unwrap_or(false)
    }

    fn matches_event_in_group(&self, event: &ExecutionEvent, group: Option<&str>) -> bool {
        self.breakpoints
            .iter()
            .enumerate()
            .any(|(index, breakpoint)| {
                self.is_effectively_enabled_at(index)
                    && group.is_none_or(|name| self.group_names[index] == name)
                    && breakpoint.matches_event(event)
            })
    }

    fn matches_snapshot_in_group(&self, snapshot: &RuntimeSnapshot, group: Option<&str>) -> bool {
        self.breakpoints
            .iter()
            .enumerate()
            .any(|(index, breakpoint)| {
                self.is_effectively_enabled_at(index)
                    && group.is_none_or(|name| self.group_names[index] == name)
                    && breakpoint.matches_snapshot(snapshot)
            })
    }

    /// Returns whether any effectively enabled breakpoint matches an event.
    pub fn matches_event(&self, event: &ExecutionEvent) -> bool {
        self.matches_event_in_group(event, None)
    }

    /// Returns whether any effectively enabled breakpoint in a group matches an event.
    pub fn matches_event_in_group_name(&self, event: &ExecutionEvent, group: &str) -> bool {
        self.matches_event_in_group(event, Some(group.trim()))
    }

    /// Returns whether any effectively enabled breakpoint matches a snapshot.
    pub fn matches_snapshot(&self, snapshot: &RuntimeSnapshot) -> bool {
        self.matches_snapshot_in_group(snapshot, None)
    }

    /// Returns whether any effectively enabled breakpoint in a group matches a snapshot.
    pub fn matches_snapshot_in_group_name(&self, snapshot: &RuntimeSnapshot, group: &str) -> bool {
        self.matches_snapshot_in_group(snapshot, Some(group.trim()))
    }

    /// Returns every effectively enabled breakpoint hit at one timeline position.
    pub fn hits_at(&self, trace: &ExecutionTrace, position: usize) -> Vec<BreakpointHit> {
        self.hits_at_filtered(trace, position, None)
    }

    /// Returns every effectively enabled breakpoint hit in one group at a timeline position.
    pub fn hits_at_in_group(
        &self,
        trace: &ExecutionTrace,
        position: usize,
        group: &str,
    ) -> Vec<BreakpointHit> {
        self.hits_at_filtered(trace, position, Some(group.trim()))
    }

    fn hits_at_filtered(
        &self,
        trace: &ExecutionTrace,
        position: usize,
        group: Option<&str>,
    ) -> Vec<BreakpointHit> {
        let Some(item) = trace.item_at(position) else {
            return Vec::new();
        };

        match item {
            TimelineItem::Event(event) => self
                .breakpoints
                .iter()
                .enumerate()
                .filter_map(|(index, breakpoint)| {
                    if !self.is_effectively_enabled_at(index)
                        || group.is_some_and(|name| self.group_names[index] != name)
                        || !breakpoint.matches_event(event)
                    {
                        return None;
                    }

                    Some(BreakpointHit {
                        breakpoint_index: index,
                        breakpoint_id: self.ids[index],
                        group: self.group_names[index].clone(),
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
                    if !self.is_effectively_enabled_at(index)
                        || group.is_some_and(|name| self.group_names[index] != name)
                    {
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
                        group: self.group_names[index].clone(),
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

    /// Returns every effectively enabled breakpoint hit in timeline order.
    pub fn matching_hits(&self, trace: &ExecutionTrace) -> Vec<BreakpointHit> {
        self.matching_hits_filtered(trace, None)
    }

    /// Returns every effectively enabled breakpoint hit in one group.
    pub fn matching_hits_in_group(
        &self,
        trace: &ExecutionTrace,
        group: &str,
    ) -> Vec<BreakpointHit> {
        self.matching_hits_filtered(trace, Some(group.trim()))
    }

    fn matching_hits_filtered(
        &self,
        trace: &ExecutionTrace,
        group: Option<&str>,
    ) -> Vec<BreakpointHit> {
        let mut hits = Vec::new();

        for position in 0..trace.timeline_len() {
            hits.extend(self.hits_at_filtered(trace, position, group));
        }

        hits
    }

    /// Returns timeline positions matching at least one effectively enabled breakpoint.
    ///
    /// Each matching timeline position appears only once.
    pub fn matching_positions(&self, trace: &ExecutionTrace) -> Vec<usize> {
        self.matching_positions_filtered(trace, None)
    }

    /// Returns matching timeline positions for one group.
    pub fn matching_positions_in_group(&self, trace: &ExecutionTrace, group: &str) -> Vec<usize> {
        self.matching_positions_filtered(trace, Some(group.trim()))
    }

    fn matching_positions_filtered(
        &self,
        trace: &ExecutionTrace,
        group: Option<&str>,
    ) -> Vec<usize> {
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

                        self.matches_event_in_group(event, group)
                    }

                    TimelineEntryKind::Snapshot { snapshot_sequence } => {
                        let snapshot = snapshot_sequence
                            .checked_sub(1)
                            .and_then(|index| trace.snapshots.get(index))?;

                        self.matches_snapshot_in_group(snapshot, group)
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
        self.next_position_after_filtered(trace, after_position, None)
    }

    /// Returns the next matching timeline position in one group.
    pub fn next_position_after_in_group(
        &self,
        trace: &ExecutionTrace,
        after_position: Option<usize>,
        group: &str,
    ) -> Option<usize> {
        self.next_position_after_filtered(trace, after_position, Some(group.trim()))
    }

    fn next_position_after_filtered(
        &self,
        trace: &ExecutionTrace,
        after_position: Option<usize>,
        group: Option<&str>,
    ) -> Option<usize> {
        let start = match after_position {
            Some(position) => position.checked_add(1)?,
            None => 0,
        };

        self.matching_positions_filtered(trace, group)
            .into_iter()
            .find(|position| *position >= start)
    }
}
