use rcompiler::evaluator::Value;
use rcompiler::parser::Statement;
use rcompiler::{
    Breakpoint, BreakpointHitKind, ExecutionEventCategory, LiveDebuggerSession,
    RuntimeSessionStatus, ValueComparison, compile,
};

fn prepare(source: &str) -> Vec<Statement> {
    compile(source).expect("test program should compile")
}

#[test]
fn new_live_debugger_starts_ready_without_execution() {
    let statements = prepare("set(score, 10)");

    let debugger = LiveDebuggerSession::new(&statements);

    assert_eq!(debugger.status(), RuntimeSessionStatus::Ready);
    assert_eq!(debugger.steps_executed(), 0);
    assert!(debugger.actions().is_empty());
    assert!(debugger.snapshots().is_empty());
    assert!(debugger.current_hits().is_empty());
}

#[test]
fn step_executes_one_statement_and_checks_breakpoints() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.add_breakpoint(Breakpoint::SourceLine { line: 1 });

    assert_eq!(debugger.step(), RuntimeSessionStatus::Paused);
    assert_eq!(debugger.get_variable("score"), Some(&Value::Number(10)));
    assert_eq!(debugger.current_hits().len(), 1);
    assert_eq!(debugger.last_hit_position(), Some(0));
}

#[test]
fn source_line_breakpoint_stops_continue_at_matching_statement() {
    let statements = prepare("set(first, 1)\nset(second, 2)\nset(third, 3)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.add_breakpoint(Breakpoint::SourceLine { line: 2 });

    assert_eq!(debugger.continue_execution(), RuntimeSessionStatus::Paused);

    assert_eq!(debugger.get_variable("first"), Some(&Value::Number(1)));
    assert_eq!(debugger.get_variable("second"), Some(&Value::Number(2)));
    assert_eq!(debugger.get_variable("third"), None);
    assert_eq!(debugger.current_hits().len(), 1);
}

#[test]
fn category_breakpoint_matches_output_events() {
    let statements = prepare("set(score, 10)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.add_breakpoint(Breakpoint::Category {
        category: ExecutionEventCategory::Output,
    });

    // The matching event is produced by the final statement.
    // Execution is therefore completed even though a breakpoint hit exists.
    assert_eq!(
        debugger.continue_execution(),
        RuntimeSessionStatus::Completed
    );

    assert_eq!(debugger.current_hits().len(), 1);

    assert!(matches!(
        debugger.current_hits()[0].kind,
        BreakpointHitKind::Event {
            category: ExecutionEventCategory::Output,
            ..
        }
    ));
}

#[test]
fn variable_value_breakpoint_matches_live_snapshot() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.add_breakpoint(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::GreaterEqual,
        value: Value::Number(10),
    });

    assert_eq!(debugger.continue_execution(), RuntimeSessionStatus::Paused);

    assert_eq!(debugger.get_variable("score"), Some(&Value::Number(10)));

    assert!(matches!(
        debugger.current_hits()[0].kind,
        BreakpointHitKind::VariableValue {
            ref name,
            actual: Value::Number(10),
            ..
        } if name == "score"
    ));
}

#[test]
fn continue_after_breakpoint_does_not_hit_the_same_position_again() {
    let statements = prepare("set(first, 1)\nset(second, 2)\nset(third, 3)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.add_breakpoint(Breakpoint::SourceLine { line: 1 });
    debugger.add_breakpoint(Breakpoint::SourceLine { line: 2 });

    assert_eq!(debugger.continue_execution(), RuntimeSessionStatus::Paused);
    assert_eq!(debugger.get_variable("first"), Some(&Value::Number(1)));
    assert_eq!(debugger.current_hits().len(), 1);

    assert_eq!(debugger.continue_execution(), RuntimeSessionStatus::Paused);
    assert_eq!(debugger.get_variable("second"), Some(&Value::Number(2)));
    assert_eq!(debugger.current_hits().len(), 1);

    assert_eq!(
        debugger.continue_execution(),
        RuntimeSessionStatus::Completed
    );
    assert_eq!(debugger.get_variable("third"), Some(&Value::Number(3)));
}

#[test]
fn disabled_breakpoint_group_does_not_interrupt_execution() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    assert!(debugger.breakpoints_mut().create_group("Variables"));

    debugger
        .add_breakpoint_to_group(
            "Variables",
            Breakpoint::VariableValue {
                name: "score".to_string(),
                comparison: ValueComparison::Equal,
                value: Value::Number(10),
            },
        )
        .expect("group should accept breakpoint");

    assert!(debugger.breakpoints_mut().disable_group("Variables"));

    assert_eq!(
        debugger.continue_execution(),
        RuntimeSessionStatus::Completed
    );

    assert!(debugger.current_hits().is_empty());
}

#[test]
fn live_trace_contains_the_recorded_events_and_snapshots() {
    let statements = prepare("set(score, 10)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    assert_eq!(
        debugger.continue_execution(),
        RuntimeSessionStatus::Completed
    );

    let trace = debugger.trace();

    assert_eq!(trace.len(), debugger.actions().len());
    assert_eq!(trace.snapshot_count(), debugger.snapshots().len());
    assert_eq!(trace.timeline_len(), trace.len() + trace.snapshot_count());
}

#[test]
fn stop_preserves_live_debugger_history() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    assert_eq!(debugger.step(), RuntimeSessionStatus::Paused);

    let action_count = debugger.actions().len();
    let snapshot_count = debugger.snapshots().len();

    assert_eq!(debugger.stop(), RuntimeSessionStatus::Stopped);
    assert_eq!(debugger.get_variable("score"), Some(&Value::Number(10)));
    assert_eq!(debugger.actions().len(), action_count);
    assert_eq!(debugger.snapshots().len(), snapshot_count);
}
