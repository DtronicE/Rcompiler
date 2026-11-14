use rcompiler::breakpoint::{BreakpointHitKind, ValueComparison};
use rcompiler::evaluator::Value;
use rcompiler::event_category::ExecutionEventCategory;
//use rcompiler::parser::Direction;
use rcompiler::trace::TimelineEntryKind;
use rcompiler::{
    Breakpoint, BreakpointSet, ExecutionScope, PlaybackStatus, TracePlayback, compile,
    evaluate_with_trace,
};

fn create_trace(source: &str) -> rcompiler::ExecutionTrace {
    let statements = compile(source).expect("Program should compile");

    evaluate_with_trace(&statements).expect("Program should execute successfully")
}

fn first_event_position(trace: &rcompiler::ExecutionTrace) -> usize {
    trace
        .timeline
        .iter()
        .position(|entry| matches!(entry.kind, TimelineEntryKind::Event { .. }))
        .expect("Trace should contain an event")
}

#[test]
fn event_hit_reports_breakpoint_and_event_details() {
    let trace = create_trace("set(score, 10)");

    let breakpoint = Breakpoint::SourceLine { line: 1 };

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(breakpoint.clone());

    let position = first_event_position(&trace);
    let hits = breakpoints.hits_at(&trace, position);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].breakpoint_index, 0);
    assert_eq!(hits[0].breakpoint, breakpoint);
    assert_eq!(hits[0].position, position);

    match &hits[0].kind {
        BreakpointHitKind::Event { category, location } => {
            assert_eq!(*category, ExecutionEventCategory::Variable);
            assert!(location.is_some());
        }
        _ => panic!("Expected an event breakpoint hit"),
    }
}

#[test]
fn conditional_hit_reports_actual_and_expected_values() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Equal,
        value: Value::Number(10),
    });

    let hits = breakpoints.matching_hits(&trace);

    assert!(!hits.is_empty());

    let hit = hits
        .iter()
        .find(|hit| matches!(hit.kind, BreakpointHitKind::VariableValue { .. }))
        .expect("Expected a conditional breakpoint hit");

    assert_eq!(hit.breakpoint_index, 0);

    match &hit.kind {
        BreakpointHitKind::VariableValue {
            name,
            comparison,
            actual,
            expected,
            scope,
            location,
        } => {
            assert_eq!(name, "score");
            assert_eq!(*comparison, ValueComparison::Equal);
            assert_eq!(*actual, Value::Number(10));
            assert_eq!(*expected, Value::Number(10));
            assert_eq!(*scope, ExecutionScope::Global);
            assert!(location.is_some());
        }
        _ => panic!("Expected a variable-value breakpoint hit"),
    }
}

#[test]
fn multiple_event_breakpoints_are_reported_at_the_same_position() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::SourceLine { line: 1 });
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let position = first_event_position(&trace);
    let hits = breakpoints.hits_at(&trace, position);

    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].breakpoint_index, 0);
    assert_eq!(hits[1].breakpoint_index, 1);

    assert!(hits.iter().all(|hit| hit.position == position));
}

#[test]
fn multiple_conditional_breakpoints_are_reported_at_the_same_snapshot() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Equal,
        value: Value::Number(10),
    });

    breakpoints.add(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Greater,
        value: Value::Number(5),
    });

    let hits = breakpoints.matching_hits(&trace);

    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].breakpoint_index, 0);
    assert_eq!(hits[1].breakpoint_index, 1);
    assert_eq!(hits[0].position, hits[1].position);
}

#[test]
fn matching_hits_preserve_timeline_order() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::SourceLine { line: 1 });
    breakpoints.add(Breakpoint::SourceLine { line: 2 });

    let hits = breakpoints.matching_hits(&trace);

    assert!(hits.len() >= 2);

    for pair in hits.windows(2) {
        assert!(pair[0].position <= pair[1].position);
    }
}

#[test]
fn invalid_timeline_position_returns_no_hits() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLine { line: 1 });

    let hits = breakpoints.hits_at(&trace, trace.timeline_len());

    assert!(hits.is_empty());
}

#[test]
fn playback_reports_hits_at_its_current_position() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Equal,
        value: Value::Number(10),
    });

    let mut playback = TracePlayback::new();

    assert!(
        playback
            .current_breakpoint_hits(&trace, &breakpoints)
            .is_empty()
    );

    let position = playback
        .continue_to_breakpoint(&trace, &breakpoints)
        .expect("Playback should find the conditional breakpoint");

    assert_eq!(playback.position(), Some(position));
    assert_eq!(playback.status(), PlaybackStatus::Paused);

    let hits = playback.current_breakpoint_hits(&trace, &breakpoints);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].position, position);

    assert!(matches!(
        hits[0].kind,
        BreakpointHitKind::VariableValue { .. }
    ));

    assert!(playback.current_state(&trace).is_some());
}

#[test]
fn inspecting_current_hits_does_not_change_playback() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLine { line: 1 });

    let mut playback = TracePlayback::new();

    playback
        .continue_to_breakpoint(&trace, &breakpoints)
        .expect("Playback should find a breakpoint");

    let original_position = playback.position();
    let original_status = playback.status();

    let _hits = playback.current_breakpoint_hits(&trace, &breakpoints);

    assert_eq!(playback.position(), original_position);
    assert_eq!(playback.status(), original_status);
}

#[test]
fn breakpoint_hit_records_do_not_change_the_execution_trace() {
    let trace = create_trace("set(score, 10)");

    let original_event_count = trace.len();
    let original_snapshot_count = trace.snapshot_count();
    let original_timeline_count = trace.timeline_len();

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::SourceLine { line: 1 });
    breakpoints.add(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Equal,
        value: Value::Number(10),
    });

    let _hits = breakpoints.matching_hits(&trace);

    assert_eq!(trace.len(), original_event_count);
    assert_eq!(trace.snapshot_count(), original_snapshot_count);
    assert_eq!(trace.timeline_len(), original_timeline_count);
}
