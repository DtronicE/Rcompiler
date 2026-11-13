use rcompiler::evaluate_with_trace;
use rcompiler::evaluator::Value;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;
use rcompiler::trace::TimelineEntryKind;

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

#[test]
fn timeline_interleaves_events_and_snapshots() {
    let source = r#"set(score, 10)
set(score, score + 5)
show(score)"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    assert_eq!(trace.events.len(), 3);
    assert_eq!(trace.snapshots.len(), 3);
    assert_eq!(trace.timeline.len(), 6);

    let expected = [
        TimelineEntryKind::Event { event_sequence: 1 },
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 1,
        },
        TimelineEntryKind::Event { event_sequence: 2 },
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 2,
        },
        TimelineEntryKind::Event { event_sequence: 3 },
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 3,
        },
    ];

    for (index, (entry, expected_kind)) in trace.timeline.iter().zip(expected.iter()).enumerate() {
        assert_eq!(entry.sequence, index + 1);
        assert_eq!(&entry.kind, expected_kind);
    }
}

#[test]
fn timeline_preserves_multiple_snapshots_at_the_same_event_position() {
    let source = r#"if(true)
    set(score, 10)
end"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    assert_eq!(trace.events.len(), 2);
    assert_eq!(trace.snapshots.len(), 2);
    assert_eq!(trace.snapshots[0].after_event_sequence, 2);
    assert_eq!(trace.snapshots[1].after_event_sequence, 2);

    assert_eq!(
        trace.timeline[2].kind,
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 1
        }
    );

    assert_eq!(
        trace.timeline[3].kind,
        TimelineEntryKind::Snapshot {
            snapshot_sequence: 2
        }
    );
}

#[test]
fn timeline_preserves_loop_iteration_snapshots() {
    let source = r#"set(count, 0)
repeat(2)
    set(count, count + 1)
end"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Loop should execute");

    assert_eq!(trace.snapshots.len(), 6);

    let expected_values = [0, 0, 1, 1, 2, 2];

    assert_eq!(
        trace
            .snapshots
            .iter()
            .map(|snapshot| snapshot.after_event_sequence)
            .collect::<Vec<_>>(),
        vec![1, 3, 4, 5, 6, 7]
    );

    for (index, (snapshot, expected)) in trace
        .snapshots
        .iter()
        .zip(expected_values.iter())
        .enumerate()
    {
        assert_eq!(snapshot.sequence, index + 1);
        assert_eq!(
            snapshot.variables.get("count"),
            Some(&Value::Number(*expected))
        );
    }

    let timeline_snapshot_sequences: Vec<usize> = trace
        .timeline
        .iter()
        .filter_map(|entry| match entry.kind {
            TimelineEntryKind::Snapshot { snapshot_sequence } => Some(snapshot_sequence),
            TimelineEntryKind::Event { .. } => None,
        })
        .collect();

    assert_eq!(timeline_snapshot_sequences, vec![1, 2, 3, 4, 5, 6]);
}

#[test]
fn timeline_sequences_are_contiguous() {
    let source = r#"set(value, 1)
set(value, value + 1)
show(value)"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    for (index, entry) in trace.timeline.iter().enumerate() {
        assert_eq!(entry.sequence, index + 1);
    }

    assert_eq!(
        trace.timeline_len(),
        trace.events.len() + trace.snapshots.len()
    );
}

#[test]
fn empty_program_has_empty_timeline() {
    let statements = prepare("");
    let trace = evaluate_with_trace(&statements).expect("Empty program should execute");

    assert!(trace.timeline.is_empty());
    assert_eq!(trace.timeline_len(), 0);
}
