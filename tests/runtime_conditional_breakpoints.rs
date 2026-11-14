use rcompiler::breakpoint::ValueComparison;
use rcompiler::evaluator::Value;
use rcompiler::{
    Breakpoint, BreakpointSet, PlaybackStatus, TracePlayback, compile, evaluate_with_trace,
};

fn create_trace(source: &str) -> rcompiler::ExecutionTrace {
    let statements = compile(source).expect("Program should compile");

    evaluate_with_trace(&statements).expect("Program should execute")
}

fn variable_breakpoint(name: &str, comparison: ValueComparison, value: Value) -> Breakpoint {
    Breakpoint::VariableValue {
        name: name.to_string(),
        comparison,
        value,
    }
}

fn matching_snapshots<'a>(
    trace: &'a rcompiler::ExecutionTrace,
    positions: &[usize],
) -> Vec<&'a rcompiler::snapshot::RuntimeSnapshot> {
    positions
        .iter()
        .map(|position| {
            trace
                .snapshot_at(*position)
                .expect("Conditional breakpoint position should contain a snapshot")
        })
        .collect()
}

#[test]
fn equality_breakpoint_matches_snapshot_with_expected_value() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::Equal,
        Value::Number(20),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].get_variable("score"), Some(&Value::Number(20)));
}

#[test]
fn inequality_breakpoint_matches_values_different_from_expected() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::NotEqual,
        Value::Number(10),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].get_variable("score"), Some(&Value::Number(20)));
}

#[test]
fn greater_than_breakpoint_matches_numeric_values() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, 20)\n\
         set(score, 30)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::Greater,
        Value::Number(15),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[0].get_variable("score"), Some(&Value::Number(20)));
    assert_eq!(snapshots[1].get_variable("score"), Some(&Value::Number(30)));
}

#[test]
fn less_equal_breakpoint_matches_numeric_values() {
    let trace = create_trace(
        "set(score, 5)\n\
         set(score, 10)\n\
         set(score, 15)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::LessEqual,
        Value::Number(10),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[0].get_variable("score"), Some(&Value::Number(5)));
    assert_eq!(snapshots[1].get_variable("score"), Some(&Value::Number(10)));
}

#[test]
fn missing_variable_does_not_match_conditional_breakpoint() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "lives",
        ValueComparison::Equal,
        Value::Number(3),
    ));

    assert!(breakpoints.matching_positions(&trace).is_empty());
}

#[test]
fn relational_comparison_with_incompatible_types_does_not_match() {
    let trace = create_trace("set(status, \"ready\")");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "status",
        ValueComparison::Greater,
        Value::Number(1),
    ));

    assert!(breakpoints.matching_positions(&trace).is_empty());
}

#[test]
fn equality_breakpoint_supports_string_values() {
    let trace = create_trace("set(status, \"ready\")");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "status",
        ValueComparison::Equal,
        Value::String("ready".to_string()),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 1);
    assert_eq!(
        snapshots[0].get_variable("status"),
        Some(&Value::String("ready".to_string()))
    );
}

#[test]
fn conditional_breakpoint_matches_multiple_loop_iterations() {
    let trace = create_trace(
        "set(score, 0)\n\
         repeat(3)\n\
             set(score, score + 1)\n\
         end",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::GreaterEqual,
        Value::Number(2),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 4);

    for snapshot in snapshots {
        let score = snapshot.get_variable("score").expect("Score should exist");

        assert!(matches!(score, Value::Number(value) if *value >= 2));
    }
}

#[test]
fn conditional_breakpoint_can_match_function_local_variables() {
    let trace = create_trace(
        "define(calculate, amount)\n\
             set(local_score, amount)\n\
             return(local_score)\n\
         end\n\
         set(answer, calculate(30))",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "local_score",
        ValueComparison::Equal,
        Value::Number(30),
    ));

    let positions = breakpoints.matching_positions(&trace);
    let snapshots = matching_snapshots(&trace, &positions);

    assert_eq!(snapshots.len(), 2);

    for snapshot in snapshots {
        assert_eq!(
            snapshot.get_variable("local_score"),
            Some(&Value::Number(30))
        );

        assert!(matches!(
            &snapshot.scope,
            rcompiler::ExecutionScope::Function { .. }
        ));
    }
}

#[test]
fn event_and_conditional_breakpoints_can_be_combined() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::Category {
        category: rcompiler::ExecutionEventCategory::Variable,
    });

    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::Equal,
        Value::Number(20),
    ));

    let positions = breakpoints.matching_positions(&trace);

    let event_positions: Vec<usize> = positions
        .iter()
        .copied()
        .filter(|position| trace.event_at(*position).is_some())
        .collect();

    let snapshot_positions: Vec<usize> = positions
        .iter()
        .copied()
        .filter(|position| trace.snapshot_at(*position).is_some())
        .collect();

    assert_eq!(event_positions.len(), 2);
    assert_eq!(snapshot_positions.len(), 1);
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn playback_continues_to_matching_conditional_snapshot() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::Greater,
        Value::Number(15),
    ));

    let expected = breakpoints.matching_positions(&trace);
    assert_eq!(expected.len(), 1);

    let mut playback = TracePlayback::new();

    let position = playback.continue_to_breakpoint(&trace, &breakpoints);

    assert_eq!(position, Some(expected[0]));
    assert_eq!(playback.position(), Some(expected[0]));
    assert_eq!(playback.status(), PlaybackStatus::Paused);

    let state = playback
        .current_state(&trace)
        .expect("Playback should stop on a snapshot");

    assert_eq!(state.get_variable("score"), Some(&Value::Number(20)));
}

#[test]
fn playback_continues_from_one_conditional_match_to_the_next() {
    let trace = create_trace(
        "set(score, 0)\n\
         repeat(3)\n\
             set(score, score + 1)\n\
         end",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::GreaterEqual,
        Value::Number(2),
    ));

    let expected = breakpoints.matching_positions(&trace);

    assert_eq!(expected.len(), 4);

    let mut playback = TracePlayback::new();

    for expected_position in &expected {
        assert_eq!(
            playback.continue_to_breakpoint(&trace, &breakpoints),
            Some(*expected_position)
        );
    }

    assert_eq!(playback.position(), Some(*expected.last().unwrap()));
    assert_eq!(playback.status(), PlaybackStatus::Paused);

    assert_eq!(playback.continue_to_breakpoint(&trace, &breakpoints), None);
    assert_eq!(playback.position(), Some(*expected.last().unwrap()));
}

#[test]
fn conditional_breakpoint_matching_does_not_modify_trace() {
    let trace = create_trace("set(score, 10)\nset(score, 20)");

    let original_event_count = trace.events.len();
    let original_snapshots = trace.snapshots.clone();
    let original_timeline = trace.timeline.clone();

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(variable_breakpoint(
        "score",
        ValueComparison::Greater,
        Value::Number(15),
    ));

    let _ = breakpoints.matching_positions(&trace);

    assert_eq!(trace.events.len(), original_event_count);
    assert_eq!(trace.snapshots, original_snapshots);
    assert_eq!(trace.timeline, original_timeline);
}

#[test]
fn duplicate_conditional_breakpoints_are_not_added() {
    let mut breakpoints = BreakpointSet::new();

    let breakpoint = variable_breakpoint("score", ValueComparison::Greater, Value::Number(10));

    breakpoints.add(breakpoint.clone());
    breakpoints.add(breakpoint);

    assert_eq!(breakpoints.len(), 1);
}
