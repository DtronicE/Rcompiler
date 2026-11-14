use rcompiler::evaluator::{GameAction, Value};
use rcompiler::lexer::tokenize;
use rcompiler::parser::{Direction, Parser};
use rcompiler::{ExecutionEvent, ExecutionEventCategory, ExecutionTrace, evaluate_with_trace};

fn prepare(source: &str) -> Vec<rcompiler::parser::Statement> {
    let tokens = tokenize(source).expect("Tokenization should succeed");
    let mut parser = Parser::new(&tokens);
    parser.parse().expect("Parsing should succeed")
}

#[test]
fn classifies_variable_events() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    let categories: Vec<_> = trace.events.iter().map(|event| event.category()).collect();

    assert_eq!(
        categories,
        vec![
            ExecutionEventCategory::Variable,
            ExecutionEventCategory::Variable,
        ]
    );
}

#[test]
fn classifies_output_events() {
    let statements = prepare("show(42)");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    assert_eq!(trace.events[0].category(), ExecutionEventCategory::Output);
}

#[test]
fn classifies_condition_events() {
    let statements = prepare("if(5 > 3)\n    show(1)\nend");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    assert!(
        trace
            .events
            .iter()
            .any(|event| event.category() == ExecutionEventCategory::Condition)
    );
}

#[test]
fn classifies_loop_events() {
    let statements = prepare("repeat(2)\n    show(1)\nend");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    assert!(
        trace
            .events
            .iter()
            .any(|event| event.category() == ExecutionEventCategory::Loop)
    );
}

#[test]
fn classifies_function_events() {
    let statements = prepare("define(calculate)\n    return(10)\nend\nset(answer, calculate())");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    assert!(
        trace
            .events
            .iter()
            .any(|event| event.category() == ExecutionEventCategory::Function)
    );
}

#[test]
fn classifies_world_events() {
    let trace = ExecutionTrace {
        events: vec![ExecutionEvent {
            sequence: 1,
            action: GameAction::Move {
                direction: Direction::Right,
                distance: 5,
            },
            location: None,
        }],
        snapshots: Vec::new(),
        timeline: Vec::new(),
    };

    assert_eq!(trace.events[0].category(), ExecutionEventCategory::World);
}

#[test]
fn category_filter_returns_only_matching_events() {
    let statements = prepare("set(score, 10)\nshow(score)\nset(score, 20)");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    let variable_events: Vec<_> = trace
        .events_by_category(ExecutionEventCategory::Variable)
        .collect();

    assert_eq!(variable_events.len(), 2);
    assert!(
        variable_events
            .iter()
            .all(|event| event.category() == ExecutionEventCategory::Variable)
    );
}

#[test]
fn category_positions_refer_to_matching_timeline_entries() {
    let statements = prepare("set(score, 10)\nshow(score)\nset(score, 20)");
    let trace = evaluate_with_trace(&statements).expect("Execution should succeed");

    let positions = trace.positions_by_category(ExecutionEventCategory::Variable);

    assert_eq!(positions.len(), 2);

    for position in positions {
        let event = trace
            .event_at(position)
            .expect("Filtered position should identify an event");

        assert_eq!(event.category(), ExecutionEventCategory::Variable);
    }
}

#[test]
fn event_categories_ignore_location_wrappers() {
    let trace = ExecutionTrace {
        events: vec![ExecutionEvent {
            sequence: 1,
            action: GameAction::Located {
                action: Box::new(GameAction::Show {
                    value: Value::Number(42),
                }),
                location: rcompiler::lexer::SourceLocation { line: 1, column: 1 },
            },
            location: None,
        }],
        snapshots: Vec::new(),
        timeline: Vec::new(),
    };

    assert_eq!(trace.events[0].category(), ExecutionEventCategory::Output);
}
