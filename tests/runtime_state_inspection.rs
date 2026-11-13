use rcompiler::evaluate_with_trace;
use rcompiler::evaluator::Value;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;
use rcompiler::snapshot::ExecutionScope;
use rcompiler::trace::TimelineItem;

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

fn snapshot_positions(trace: &rcompiler::ExecutionTrace) -> Vec<usize> {
    trace
        .timeline
        .iter()
        .enumerate()
        .filter_map(|(position, entry)| {
            matches!(
                entry.kind,
                rcompiler::trace::TimelineEntryKind::Snapshot { .. }
            )
            .then_some(position)
        })
        .collect()
}

#[test]
fn snapshot_can_inspect_variable_values() {
    let statements = prepare(
        "set(score, 10)\n\
         set(score, score + 5)",
    );

    let trace = evaluate_with_trace(&statements).expect("Program should execute");
    let positions = snapshot_positions(&trace);

    assert_eq!(positions.len(), 2);

    assert_eq!(
        trace.variable_at(positions[0], "score"),
        Some(&Value::Number(10))
    );

    assert_eq!(
        trace.variable_at(positions[1], "score"),
        Some(&Value::Number(15))
    );
}

#[test]
fn snapshot_can_list_and_count_variables() {
    let statements = prepare(
        "set(score, 10)\n\
         set(level, 3)",
    );

    let trace = evaluate_with_trace(&statements).expect("Program should execute");
    let positions = snapshot_positions(&trace);
    let snapshot = trace
        .state_at(*positions.last().expect("Snapshot should exist"))
        .expect("State should exist");

    assert_eq!(snapshot.variable_count(), 2);
    assert!(snapshot.has_variable("score"));
    assert!(snapshot.has_variable("level"));
    assert!(!snapshot.has_variable("missing"));

    let mut names: Vec<&str> = snapshot.variable_names().collect();
    names.sort_unstable();

    assert_eq!(names, vec!["level", "score"]);
}

#[test]
fn snapshot_can_identify_constants() {
    let statements = prepare(
        "const(MAX_SCORE, 100)\n\
         set(score, 50)",
    );

    let trace = evaluate_with_trace(&statements).expect("Program should execute");
    let positions = snapshot_positions(&trace);
    let snapshot = trace
        .state_at(*positions.last().expect("Snapshot should exist"))
        .expect("State should exist");

    assert!(snapshot.is_constant("MAX_SCORE"));
    assert!(!snapshot.is_constant("score"));
    assert!(!snapshot.is_constant("missing"));
}

#[test]
fn trace_can_inspect_scope_at_timeline_position() {
    let statements = prepare(
        "define(calculate, amount)\n\
         set(total, amount)\n\
         return(total)\n\
         end\n\
         set(answer, calculate(30))",
    );

    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    let global_position = snapshot_positions(&trace)
        .into_iter()
        .find(|position| matches!(trace.scope_at(*position), Some(ExecutionScope::Global)))
        .expect("Global snapshot should exist");

    assert_eq!(
        trace.scope_at(global_position),
        Some(&ExecutionScope::Global)
    );

    let function_position = snapshot_positions(&trace)
        .into_iter()
        .find(|position| {
            matches!(
                trace.scope_at(*position),
                Some(ExecutionScope::Function { name }) if name == "calculate"
            )
        })
        .expect("Function snapshot should exist");

    assert_eq!(
        trace.scope_at(function_position),
        Some(&ExecutionScope::Function {
            name: "calculate".to_string()
        })
    );

    assert_eq!(
        trace.variable_at(function_position, "total"),
        Some(&Value::Number(30))
    );
}

#[test]
fn trace_can_inspect_source_location() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    let position = snapshot_positions(&trace)[0];

    let location = trace
        .location_at(position)
        .expect("Snapshot should have a source location");

    assert_eq!(location.line, 1);
}

#[test]
fn state_inspection_returns_none_for_event_positions() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    let event_position = trace
        .timeline
        .iter()
        .position(|entry| {
            matches!(
                entry.kind,
                rcompiler::trace::TimelineEntryKind::Event { .. }
            )
        })
        .expect("Event should exist");

    assert!(matches!(
        trace.item_at(event_position),
        Some(TimelineItem::Event(_))
    ));

    assert!(trace.state_at(event_position).is_none());
    assert!(trace.variable_at(event_position, "score").is_none());
    assert!(trace.scope_at(event_position).is_none());
    assert!(trace.location_at(event_position).is_none());
}

#[test]
fn state_inspection_handles_invalid_positions() {
    let statements = prepare("set(score, 10)");
    let trace = evaluate_with_trace(&statements).expect("Program should execute");

    let invalid_position = trace.timeline_len();

    assert!(trace.state_at(invalid_position).is_none());
    assert!(trace.variable_at(invalid_position, "score").is_none());
    assert!(trace.scope_at(invalid_position).is_none());
    assert!(trace.location_at(invalid_position).is_none());
}

#[test]
fn empty_program_has_no_inspectable_state() {
    let statements = prepare("");
    let trace = evaluate_with_trace(&statements).expect("Empty program should execute");

    assert_eq!(trace.timeline_len(), 0);
    assert_eq!(trace.snapshot_count(), 0);
    assert!(trace.state_at(0).is_none());
    assert!(trace.variable_at(0, "score").is_none());
    assert!(trace.scope_at(0).is_none());
    assert!(trace.location_at(0).is_none());
}
