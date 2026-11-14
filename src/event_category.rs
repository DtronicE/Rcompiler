use crate::evaluator::GameAction;
use crate::trace::{ExecutionEvent, ExecutionTrace, TimelineEntryKind};

/// Broad categories used to organize runtime execution events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExecutionEventCategory {
    /// Variable creation and modification.
    Variable,

    /// Values explicitly displayed by the program.
    Output,

    /// Condition evaluations.
    Condition,

    /// Repeat and while loop lifecycle events.
    Loop,

    /// Function definition, invocation, return, and completion.
    Function,

    /// World actions such as movement.
    World,
}

impl ExecutionEvent {
    /// Returns the category of this runtime event.
    ///
    /// Located wrappers are recursively unwrapped so source metadata
    /// does not affect event classification.
    pub fn category(&self) -> ExecutionEventCategory {
        classify_action(&self.action)
    }
}

fn classify_action(action: &GameAction) -> ExecutionEventCategory {
    match action {
        GameAction::Located { action, .. } => classify_action(action),

        GameAction::VariableCreated { .. } | GameAction::VariableUpdated { .. } => {
            ExecutionEventCategory::Variable
        }

        GameAction::Show { .. } => ExecutionEventCategory::Output,

        GameAction::ConditionEvaluated { .. } => ExecutionEventCategory::Condition,

        GameAction::LoopStarted { .. }
        | GameAction::LoopIteration { .. }
        | GameAction::LoopEnded { .. }
        | GameAction::WhileStarted
        | GameAction::WhileIteration { .. }
        | GameAction::WhileEnded { .. } => ExecutionEventCategory::Loop,

        GameAction::FunctionDefined { .. }
        | GameAction::FunctionCalled { .. }
        | GameAction::FunctionReturned { .. }
        | GameAction::FunctionEnded { .. } => ExecutionEventCategory::Function,

        GameAction::Move { .. } => ExecutionEventCategory::World,
    }
}

impl ExecutionTrace {
    /// Returns runtime events belonging to the requested category.
    ///
    /// Events retain their original execution order.
    pub fn events_by_category(
        &self,
        category: ExecutionEventCategory,
    ) -> impl Iterator<Item = &ExecutionEvent> {
        self.events
            .iter()
            .filter(move |event| event.category() == category)
    }

    /// Returns zero-based timeline positions of events belonging
    /// to the requested category.
    ///
    /// Snapshot entries are excluded. The original timeline is unchanged.
    pub fn positions_by_category(&self, category: ExecutionEventCategory) -> Vec<usize> {
        self.timeline
            .iter()
            .enumerate()
            .filter_map(|(position, entry)| {
                let TimelineEntryKind::Event { event_sequence } = &entry.kind else {
                    return None;
                };

                let event = event_sequence
                    .checked_sub(1)
                    .and_then(|index| self.events.get(index))?;

                (event.category() == category).then_some(position)
            })
            .collect()
    }

    /// Returns original timeline positions matching the selected categories.
    ///
    /// Snapshot entries are always retained, regardless of the selected
    /// categories. Event entries are retained only when their category
    /// appears in `categories`.
    ///
    /// An empty category list therefore returns snapshot positions only.
    ///
    /// Positions refer to the original timeline. The execution trace
    /// itself is never modified or reordered.
    pub fn filtered_timeline_positions(&self, categories: &[ExecutionEventCategory]) -> Vec<usize> {
        self.timeline
            .iter()
            .enumerate()
            .filter_map(|(position, entry)| match &entry.kind {
                TimelineEntryKind::Snapshot { .. } => Some(position),

                TimelineEntryKind::Event { event_sequence } => {
                    let event = event_sequence
                        .checked_sub(1)
                        .and_then(|index| self.events.get(index))?;

                    categories.contains(&event.category()).then_some(position)
                }
            })
            .collect()
    }
}
