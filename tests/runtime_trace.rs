use rcompiler::evaluate_with_trace;
use rcompiler::evaluator::GameAction;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");

    let mut parser = Parser::new(&tokens);

    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

fn actions(trace: &rcompiler::ExecutionTrace) -> Vec<&GameAction> {
    trace.events.iter().map(|event| &event.action).collect()
}

#[test]
fn execution_trace_records_events_in_order() {
    let source = r#"set(score, 10)
set(score, score + 5)
show(score)"#;

    let statements = prepare(source);

    let trace = evaluate_with_trace(&statements).expect("Program should execute successfully");

    assert_eq!(trace.len(), 3);

    for (index, event) in trace.events.iter().enumerate() {
        assert_eq!(event.sequence, index + 1);
    }
}

#[test]
fn execution_trace_preserves_variable_actions() {
    let source = r#"set(score, 10)
set(score, score + 5)
show(score)"#;

    let statements = prepare(source);

    let trace = evaluate_with_trace(&statements).expect("Program should execute successfully");

    assert!(matches!(trace.events[0].action, GameAction::Located { .. }));
    assert!(matches!(trace.events[1].action, GameAction::Located { .. }));
    assert!(matches!(trace.events[2].action, GameAction::Located { .. }));
}

#[test]
fn execution_trace_preserves_source_locations() {
    let source = r#"set(score, 10)
set(score, score + 5)
show(score)"#;

    let statements = prepare(source);

    let trace = evaluate_with_trace(&statements).expect("Program should execute successfully");

    for event in &trace.events {
        assert!(
            event.location.is_some(),
            "Every statement event should retain its source location"
        );
    }

    assert_eq!(trace.events[0].location.as_ref().unwrap().line, 1);
    assert_eq!(trace.events[1].location.as_ref().unwrap().line, 2);
    assert_eq!(trace.events[2].location.as_ref().unwrap().line, 3);
}

#[test]
fn empty_program_produces_empty_trace() {
    let statements = prepare("");

    let trace =
        evaluate_with_trace(&statements).expect("Empty program should execute successfully");

    assert!(trace.is_empty());
    assert_eq!(trace.len(), 0);
}

#[test]
fn execution_trace_preserves_runtime_errors() {
    let source = r#"set(result, 10 / 0)"#;

    let statements = prepare(source);

    let error = evaluate_with_trace(&statements)
        .expect_err("Division by zero should produce a runtime error");

    assert!(error.message.contains("Division by zero"));
    assert!(error.location.is_some());
}

#[test]
fn execution_trace_records_loop_control_flow_in_order() {
    let source = r#"
        set(count, 0)

        repeat(2)
            set(count, count + 1)
        end
    "#;

    let statements = prepare(source);

    let trace = evaluate_with_trace(&statements).expect("Loop should execute successfully");

    let actions = actions(&trace);

    let loop_started = actions
        .iter()
        .position(|action| {
            matches!(
                action,
                GameAction::Located { action, .. }
                    if matches!(action.as_ref(), GameAction::LoopStarted { count: 2 })
            )
        })
        .expect("Trace should contain loop start");

    let iterations: Vec<usize> = actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| {
            if matches!(
                action,
                GameAction::Located { action, .. }
                    if matches!(action.as_ref(), GameAction::LoopIteration { .. })
            ) {
                Some(index)
            } else {
                None
            }
        })
        .collect();

    let loop_ended = actions
        .iter()
        .position(|action| {
            matches!(
                action,
                GameAction::Located { action, .. }
                    if matches!(action.as_ref(), GameAction::LoopEnded { completed: true })
            )
        })
        .expect("Trace should contain successful loop completion");

    assert_eq!(iterations.len(), 2);
    assert!(loop_started < iterations[0]);
    assert!(iterations[0] < iterations[1]);
    assert!(iterations[1] < loop_ended);
}

#[test]
fn execution_trace_records_function_lifecycle_in_order() {
    let source = r#"
        define(add, a, b)
            return(a + b)
        end

        set(result, add(10, 20))
        show(result)
    "#;

    let statements = prepare(source);

    let trace = evaluate_with_trace(&statements).expect("Function should execute successfully");

    let actions = actions(&trace);

    let function_defined = actions
        .iter()
        .position(|action| matches!(
            action,
            GameAction::Located { action, .. }
                if matches!(action.as_ref(), GameAction::FunctionDefined { name } if name == "add")
        ))
        .expect("Trace should contain function definition");

    let function_called = actions
        .iter()
        .position(|action| matches!(
            action,
            GameAction::Located { action, .. }
                if matches!(action.as_ref(), GameAction::FunctionCalled { name } if name == "add")
        ))
        .expect("Trace should contain function call");

    let function_returned = actions
        .iter()
        .position(|action| matches!(
            action,
            GameAction::Located { action, .. }
                if matches!(action.as_ref(), GameAction::FunctionReturned { name, .. } if name == "add")
        ))
        .expect("Trace should contain function return");

    let function_ended = actions
        .iter()
        .position(|action| matches!(
            action,
            GameAction::Located { action, .. }
                if matches!(action.as_ref(), GameAction::FunctionEnded { name } if name == "add")
        ))
        .expect("Trace should contain function exit");

    assert!(function_defined < function_called);
    assert!(function_called < function_returned);
    assert!(function_returned < function_ended);
}
