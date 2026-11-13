use rcompiler::evaluator::Value;
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::semantic::analyze;
use rcompiler::{ExecutionScope, evaluate_with_trace};

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");
    analyze(&statements).expect("Semantic analysis should succeed");
    statements
}

#[test]
fn snapshots_capture_variable_creation_and_updates() {
    let source = r#"set(score, 10)
set(score, score + 5)
show(score)"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Program should execute successfully");

    assert_eq!(trace.snapshots.len(), 3);

    assert_eq!(trace.snapshots[0].sequence, 1);
    assert_eq!(
        trace.snapshots[0].variables.get("score"),
        Some(&Value::Number(10))
    );

    assert_eq!(trace.snapshots[1].sequence, 2);
    assert_eq!(
        trace.snapshots[1].variables.get("score"),
        Some(&Value::Number(15))
    );

    assert_eq!(trace.snapshots[2].sequence, 3);
    assert_eq!(
        trace.snapshots[2].variables.get("score"),
        Some(&Value::Number(15))
    );
}

#[test]
fn snapshots_capture_loop_iteration_state() {
    let source = r#"
        set(count, 0)
        repeat(2)
            set(count, count + 1)
        end
        show(count)
    "#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Loop should execute successfully");

    let count_values: Vec<&Value> = trace
        .snapshots
        .iter()
        .filter_map(|snapshot| snapshot.variables.get("count"))
        .collect();

    assert!(count_values.contains(&&Value::Number(0)));
    assert!(count_values.contains(&&Value::Number(1)));
    assert!(count_values.contains(&&Value::Number(2)));

    assert!(trace.snapshots.len() > 4);
}

#[test]
fn snapshots_preserve_array_contents() {
    let source = r#"set(inventory, ["key", "map"])
push(inventory, "treasure")"#;

    let statements = prepare(source);
    let trace =
        evaluate_with_trace(&statements).expect("Array program should execute successfully");

    assert_eq!(trace.snapshots.len(), 2);

    assert_eq!(
        trace.snapshots[0].variables.get("inventory"),
        Some(&Value::Array(vec![
            Value::String("key".to_string()),
            Value::String("map".to_string()),
        ]))
    );

    assert_eq!(
        trace.snapshots[1].variables.get("inventory"),
        Some(&Value::Array(vec![
            Value::String("key".to_string()),
            Value::String("map".to_string()),
            Value::String("treasure".to_string()),
        ]))
    );
}

#[test]
fn snapshots_track_constant_names() {
    let source = r#"const(MAX_SCORE, 100)
show(MAX_SCORE)"#;

    let statements = prepare(source);
    let trace =
        evaluate_with_trace(&statements).expect("Constant program should execute successfully");

    assert_eq!(trace.snapshots.len(), 2);
    assert!(trace.snapshots[0].constants.contains("MAX_SCORE"));
    assert!(trace.snapshots[1].constants.contains("MAX_SCORE"));
}

#[test]
fn snapshots_preserve_function_local_scope() {
    let source = r#"
        define(add, a, b)
            set(total, a + b)
            return(total)
        end
        set(answer, add(10, 20))
    "#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Function should execute successfully");

    let function_snapshots: Vec<_> = trace
        .snapshots
        .iter()
        .filter(|snapshot| {
            snapshot.scope
                == (ExecutionScope::Function {
                    name: "add".to_string(),
                })
        })
        .collect();

    assert!(!function_snapshots.is_empty());

    let local_state = function_snapshots
        .iter()
        .find(|snapshot| snapshot.variables.get("total") == Some(&Value::Number(30)))
        .expect("Function snapshot should contain its calculated local variable");

    assert_eq!(local_state.variables.get("a"), Some(&Value::Number(10)));
    assert_eq!(local_state.variables.get("b"), Some(&Value::Number(20)));

    let global_snapshot = trace
        .snapshots
        .iter()
        .rev()
        .find(|snapshot| snapshot.scope == ExecutionScope::Global)
        .expect("Execution should contain a global snapshot");

    assert_eq!(
        global_snapshot.variables.get("answer"),
        Some(&Value::Number(30))
    );
    assert!(!global_snapshot.variables.contains_key("total"));
}

#[test]
fn snapshots_capture_function_return_boundary() {
    let source = r#"define(add, a, b)
    set(total, a + b)
    return(total)
end
set(answer, add(10, 20))"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Function should execute successfully");

    let return_snapshot = trace
        .snapshots
        .iter()
        .find(|snapshot| {
            snapshot.scope
                == (ExecutionScope::Function {
                    name: "add".to_string(),
                })
                && snapshot
                    .location
                    .as_ref()
                    .is_some_and(|location| location.line == 3)
        })
        .expect("Return statement should produce a function-scoped snapshot");

    assert_eq!(
        return_snapshot.variables.get("total"),
        Some(&Value::Number(30))
    );
}

#[test]
fn snapshots_have_ordered_sequences_and_source_locations() {
    let source = r#"set(score, 10)
set(score, 20)
show(score)"#;

    let statements = prepare(source);
    let trace = evaluate_with_trace(&statements).expect("Program should execute successfully");

    for (index, snapshot) in trace.snapshots.iter().enumerate() {
        assert_eq!(snapshot.sequence, index + 1);
        assert!(snapshot.location.is_some());
    }

    assert_eq!(trace.snapshots[0].location.as_ref().unwrap().line, 1);
    assert_eq!(trace.snapshots[1].location.as_ref().unwrap().line, 2);
    assert_eq!(trace.snapshots[2].location.as_ref().unwrap().line, 3);
}

#[test]
fn empty_program_produces_no_snapshots() {
    let statements = prepare("");
    let trace =
        evaluate_with_trace(&statements).expect("Empty program should execute successfully");

    assert!(trace.snapshots.is_empty());
    assert_eq!(trace.snapshot_count(), 0);
}
