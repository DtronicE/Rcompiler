use rcompiler::debugger::DebuggerSession;
use rcompiler::evaluator::Value;
use rcompiler::lexer::tokenize;
use rcompiler::parser::Parser;
use rcompiler::semantic::analyze;
use rcompiler::trace::TimelineItem;
use rcompiler::{
    Breakpoint, ExecutionEventCategory, ExecutionScope, PlaybackStatus, ValueComparison,
    evaluate_with_trace,
};

fn prepare(source: &str) -> rcompiler::ExecutionTrace {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    evaluate_with_trace(&statements).expect("Program should execute")
}

#[test]
fn new_session_starts_paused_without_a_position() {
    let trace = prepare("set(score, 10)");
    let session = DebuggerSession::new(&trace);

    assert_eq!(session.status(), PlaybackStatus::Paused);
    assert_eq!(session.position(), None);
    assert!(!session.is_finished());
    assert!(session.configured_breakpoints().is_empty());
}

#[test]
fn session_exposes_its_original_trace() {
    let trace = prepare("set(score, 10)");
    let session = DebuggerSession::new(&trace);

    assert_eq!(session.trace().timeline_len(), trace.timeline_len());
}

#[test]
fn play_starts_at_the_first_timeline_entry() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.play();

    assert_eq!(session.status(), PlaybackStatus::Playing);
    assert_eq!(session.position(), Some(0));
}

#[test]
fn pause_preserves_the_current_position() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.play();
    session.pause();

    assert_eq!(session.status(), PlaybackStatus::Paused);
    assert_eq!(session.position(), Some(0));
}

#[test]
fn session_can_step_forward_and_backward() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    assert_eq!(session.step_forward(), Some(0));
    assert_eq!(session.step_forward(), Some(1));
    assert_eq!(session.step_backward(), Some(0));

    assert_eq!(session.position(), Some(0));
    assert_eq!(session.status(), PlaybackStatus::Paused);
}

#[test]
fn restart_resets_the_session() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.play();
    session.step_forward();
    session.restart();

    assert_eq!(session.position(), None);
    assert_eq!(session.status(), PlaybackStatus::Paused);
}

#[test]
fn current_item_exposes_the_selected_event() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();

    assert!(matches!(
        session.current_item(),
        Some(TimelineItem::Event(_))
    ));

    assert!(session.current_event().is_some());
    assert!(session.current_snapshot().is_none());
}

#[test]
fn current_item_exposes_the_selected_snapshot() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();
    session.step_forward();

    assert!(matches!(
        session.current_item(),
        Some(TimelineItem::Snapshot(_))
    ));

    assert!(session.current_event().is_none());
    assert!(session.current_snapshot().is_some());
}

#[test]
fn session_can_inspect_current_variable_values() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();
    session.step_forward();

    assert_eq!(session.current_variable("score"), Some(&Value::Number(10)));
}

#[test]
fn variable_inspection_returns_none_at_event_positions() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();

    assert!(session.current_state().is_none());
    assert!(session.current_variable("score").is_none());
}

#[test]
fn session_can_inspect_current_execution_scope() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();
    session.step_forward();

    assert_eq!(session.current_scope(), Some(&ExecutionScope::Global));
}

#[test]
fn session_can_inspect_current_source_location() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.step_forward();

    let location = session
        .current_source_location()
        .expect("Event should have a source location");

    assert_eq!(location.line, 1);
}

#[test]
fn default_breakpoints_can_be_added_and_inspected() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    let id = session.add_breakpoint(Breakpoint::SourceLine { line: 1 });

    let breakpoint = session
        .breakpoint(id)
        .expect("Breakpoint should be inspectable");

    assert_eq!(breakpoint.id, id);
    assert!(breakpoint.enabled);
    assert_eq!(breakpoint.group, "Default");
}

#[test]
fn named_breakpoint_groups_can_be_managed() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    assert!(session.create_breakpoint_group("Variables"));

    let id = session
        .add_breakpoint_to_group("Variables", Breakpoint::SourceLine { line: 1 })
        .expect("Breakpoint should be added to the group");

    assert_eq!(session.breakpoint(id).unwrap().group, "Variables");

    assert!(session.set_breakpoint_group_enabled("Variables", false));

    let group = session
        .breakpoint_groups()
        .into_iter()
        .find(|group| group.name == "Variables")
        .unwrap();

    assert!(!group.enabled);
    assert_eq!(group.breakpoint_count, 1);
}

#[test]
fn individual_breakpoints_can_be_disabled() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    let id = session.add_breakpoint(Breakpoint::SourceLine { line: 1 });

    assert!(session.set_breakpoint_enabled(id, false));
    assert!(!session.breakpoint(id).unwrap().enabled);
}

#[test]
fn continue_moves_to_the_next_breakpoint_and_pauses() {
    let trace = prepare("set(score, 10)\nset(score, 20)");
    let mut session = DebuggerSession::new(&trace);

    session.add_breakpoint(Breakpoint::SourceLine { line: 2 });

    let position = session
        .continue_to_breakpoint()
        .expect("Second source line should match");

    assert_eq!(session.position(), Some(position));
    assert_eq!(session.status(), PlaybackStatus::Paused);

    let event = session
        .current_event()
        .expect("Source breakpoint should select an event");

    assert_eq!(event.location.as_ref().unwrap().line, 2);
}

#[test]
fn continue_can_find_conditional_breakpoints() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    session.add_breakpoint(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Greater,
        value: Value::Number(5),
    });

    let position = session
        .continue_to_breakpoint()
        .expect("Variable snapshot should match");

    assert!(session.current_state().is_some());
    assert_eq!(session.current_variable("score"), Some(&Value::Number(10)));
    assert_eq!(session.position(), Some(position));
}

#[test]
fn current_breakpoint_hits_are_inspectable() {
    let trace = prepare("set(score, 10)");
    let mut session = DebuggerSession::new(&trace);

    let id = session.add_breakpoint(Breakpoint::SourceLine { line: 1 });

    session.continue_to_breakpoint();

    let hits = session.current_breakpoint_hits();

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].breakpoint_id, id);
    assert_eq!(Some(hits[0].position), session.position());
}

#[test]
fn breakpoint_search_can_be_filtered_by_group() {
    let trace = prepare("set(score, 10)\nshow(score)");
    let mut session = DebuggerSession::new(&trace);

    session.create_breakpoint_group("Output");

    session.add_breakpoint_to_group(
        "Output",
        Breakpoint::Category {
            category: ExecutionEventCategory::Output,
        },
    );

    let output_positions = session.matching_breakpoint_positions_in_group("Output");

    assert!(!output_positions.is_empty());

    let all_hits = session.matching_breakpoint_hits_in_group("Output");

    assert!(!all_hits.is_empty());
    assert!(all_hits.iter().all(|hit| hit.group == "Output"));
}

#[test]
fn category_filtering_preserves_original_timeline_positions() {
    let trace = prepare("set(score, 10)\nshow(score)");
    let session = DebuggerSession::new(&trace);

    let positions = session.filtered_timeline_positions(&[ExecutionEventCategory::Output]);

    assert!(!positions.is_empty());

    for position in positions {
        assert!(trace.item_at(position).is_some());
    }
}

#[test]
fn session_does_not_modify_the_recorded_execution_trace() {
    let trace = prepare("set(score, 10)\nshow(score)");

    let original_events = trace.len();
    let original_snapshots = trace.snapshot_count();
    let original_timeline = trace.timeline_len();

    let mut session = DebuggerSession::new(&trace);

    session.add_breakpoint(Breakpoint::SourceLine { line: 1 });
    session.play();
    session.step_forward();
    session.continue_to_breakpoint();
    session.restart();

    assert_eq!(trace.len(), original_events);
    assert_eq!(trace.snapshot_count(), original_snapshots);
    assert_eq!(trace.timeline_len(), original_timeline);
}
