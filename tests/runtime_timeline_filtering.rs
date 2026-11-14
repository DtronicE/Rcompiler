use rcompiler::event_category::ExecutionEventCategory;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::trace::TimelineItem;
use rcompiler::{ExecutionTrace, evaluate_with_trace};

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Tokenization should succeed");
    let mut parser = Parser::new(&tokens);
    parser.parse().expect("Parsing should succeed")
}

fn create_trace() -> ExecutionTrace {
    let statements = prepare("set(score, 10)\nshow(score)\nset(score, 20)");

    evaluate_with_trace(&statements).expect("Execution should succeed")
}

#[test]
fn filtering_preserves_all_snapshots() {
    let trace = create_trace();

    let positions = trace.filtered_timeline_positions(&[ExecutionEventCategory::Output]);

    let snapshot_positions = positions
        .iter()
        .filter(|&&position| trace.snapshot_at(position).is_some())
        .count();

    assert_eq!(snapshot_positions, trace.snapshot_count());
}

#[test]
fn filtering_includes_only_selected_event_categories() {
    let trace = create_trace();

    let positions = trace.filtered_timeline_positions(&[ExecutionEventCategory::Variable]);

    for position in positions {
        match trace.item_at(position).expect("Position should be valid") {
            TimelineItem::Snapshot(_) => {}

            TimelineItem::Event(event) => {
                assert_eq!(event.category(), ExecutionEventCategory::Variable);
            }
        }
    }
}

#[test]
fn filtering_supports_multiple_categories() {
    let trace = create_trace();

    let positions = trace.filtered_timeline_positions(&[
        ExecutionEventCategory::Variable,
        ExecutionEventCategory::Output,
    ]);

    let event_count = positions
        .iter()
        .filter(|&&position| trace.event_at(position).is_some())
        .count();

    assert_eq!(event_count, trace.events.len());
}

#[test]
fn empty_category_filter_preserves_snapshots_only() {
    let trace = create_trace();

    let positions = trace.filtered_timeline_positions(&[]);

    assert_eq!(positions.len(), trace.snapshot_count());

    for position in positions {
        assert!(trace.snapshot_at(position).is_some());
    }
}

#[test]
fn filtering_preserves_original_timeline_positions_and_order() {
    let trace = create_trace();
    let original_timeline = trace.timeline.clone();

    let positions = trace.filtered_timeline_positions(&[
        ExecutionEventCategory::Variable,
        ExecutionEventCategory::Output,
    ]);

    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));

    for &position in &positions {
        assert!(trace.timeline_entry_at(position).is_some());
    }

    assert_eq!(trace.timeline, original_timeline);
}

#[test]
fn selecting_all_categories_returns_the_complete_timeline() {
    let trace = create_trace();

    let positions = trace.filtered_timeline_positions(&[
        ExecutionEventCategory::Variable,
        ExecutionEventCategory::Output,
        ExecutionEventCategory::Condition,
        ExecutionEventCategory::Loop,
        ExecutionEventCategory::Function,
        ExecutionEventCategory::World,
    ]);

    assert_eq!(positions.len(), trace.timeline_len());

    for (expected, actual) in positions.iter().enumerate() {
        assert_eq!(*actual, expected);
    }
}
