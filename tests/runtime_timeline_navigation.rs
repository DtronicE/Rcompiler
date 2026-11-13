use rcompiler::evaluate_with_trace;
use rcompiler::evaluator::Value;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;
use rcompiler::trace::{TimelineEntryKind, TimelineItem};

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

#[test]
fn timeline_entry_can_be_retrieved_by_position() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    let first = trace
        .timeline_entry_at(0)
        .expect("First entry should exist");
    let second = trace
        .timeline_entry_at(1)
        .expect("Second entry should exist");

    assert_eq!(first.sequence, 1);
    assert_eq!(first.kind, TimelineEntryKind::Event { event_sequence: 1 });

    assert_eq!(second.sequence, 2);
    assert_eq!(
        second.kind,
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 1
        }
    );

    assert!(trace.timeline_entry_at(2).is_none());
}

#[test]
fn item_at_retrieves_events_and_snapshots() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    match trace.item_at(0).expect("Event should exist") {
        TimelineItem::Event(event) => {
            assert_eq!(event.sequence, 1);
        }
        TimelineItem::Snapshot(_) => panic!("Expected an event"),
    }

    match trace.item_at(1).expect("Snapshot should exist") {
        TimelineItem::Snapshot(snapshot) => {
            assert_eq!(snapshot.sequence, 1);
            assert_eq!(snapshot.variables.get("score"), Some(&Value::Number(10)));
        }
        TimelineItem::Event(_) => panic!("Expected a snapshot"),
    }

    assert!(trace.item_at(2).is_none());
}

#[test]
fn event_and_snapshot_accessors_return_only_matching_items() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    assert!(trace.event_at(0).is_some());
    assert!(trace.snapshot_at(0).is_none());

    assert!(trace.event_at(1).is_none());
    assert!(trace.snapshot_at(1).is_some());

    assert!(trace.event_at(2).is_none());
    assert!(trace.snapshot_at(2).is_none());
}

#[test]
fn navigation_moves_forward_and_backward_safely() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    assert_eq!(trace.next_position(0), Some(1));
    assert_eq!(trace.next_position(1), None);
    assert_eq!(trace.next_position(2), None);

    assert_eq!(trace.previous_position(1), Some(0));
    assert_eq!(trace.previous_position(0), None);
    assert_eq!(trace.previous_position(2), None);
}

#[test]
fn empty_timeline_has_no_retrievable_items_or_navigation() {
    let statements = prepare("");
    let trace = evaluate_with_trace(&statements).expect("Empty program should execute");

    assert_eq!(trace.timeline_len(), 0);
    assert!(trace.timeline_entry_at(0).is_none());
    assert!(trace.item_at(0).is_none());
    assert!(trace.event_at(0).is_none());
    assert!(trace.snapshot_at(0).is_none());
    assert_eq!(trace.next_position(0), None);
    assert_eq!(trace.previous_position(0), None);
}
