use rcompiler::visualization::{
    DirectionDto, ExecutionScopeDto, RuntimeErrorDto, RuntimeEventCategoryDto, RuntimeEventKindDto,
    RuntimeStatusDto, RuntimeValueDto, RuntimeVisualizationState, SourceLocationDto,
    TimelineReferenceDto, VISUALIZATION_SCHEMA_VERSION,
};
use rcompiler::{LiveDebuggerSession, RuntimeSessionStatus, compile};

fn prepare(source: &str) -> Vec<rcompiler::parser::Statement> {
    compile(source).expect("test program should compile")
}

fn run_to_completion(debugger: &mut LiveDebuggerSession) {
    for _ in 0..500 {
        match debugger.status() {
            RuntimeSessionStatus::Completed => return,
            RuntimeSessionStatus::Failed => {
                panic!("Runtime failed: {:?}", debugger.error());
            }
            RuntimeSessionStatus::Stopped => {
                panic!("Runtime unexpectedly stopped");
            }
            _ => {
                debugger.step();
            }
        }
    }

    panic!("Runtime did not complete within the expected number of steps");
}

fn run_until_terminal(debugger: &mut LiveDebuggerSession) {
    for _ in 0..500 {
        match debugger.status() {
            RuntimeSessionStatus::Completed
            | RuntimeSessionStatus::Failed
            | RuntimeSessionStatus::Stopped => return,
            _ => {
                debugger.step();
            }
        }
    }

    panic!("Runtime did not reach a terminal state within the expected number of steps");
}

#[test]
fn new_debugger_produces_empty_visualization_state() {
    let statements = prepare("set(score, 10)");
    let debugger = LiveDebuggerSession::new(&statements);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(state.schema_version, VISUALIZATION_SCHEMA_VERSION);
    assert_eq!(state.status, RuntimeStatusDto::Ready);
    assert_eq!(state.steps_executed, 0);
    assert!(state.events.is_empty());
    assert!(state.snapshots.is_empty());
    assert!(state.timeline.is_empty());
    assert!(state.current_location.is_none());
    assert!(state.error.is_none());
}

#[test]
fn visualization_state_contains_actual_runtime_events() {
    let statements = prepare("set(score, 10)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    assert_eq!(
        debugger.continue_execution(),
        RuntimeSessionStatus::Completed
    );

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(state.status, RuntimeStatusDto::Completed);
    assert_eq!(state.steps_executed, 2);
    assert_eq!(state.events.len(), 2);

    assert!(matches!(
        state.events[0].kind,
        RuntimeEventKindDto::VariableCreated {
            ref name,
            value: RuntimeValueDto::Number(10)
        } if name == "score"
    ));

    assert_eq!(state.events[0].category, RuntimeEventCategoryDto::Variable);

    assert!(matches!(
        state.events[1].kind,
        RuntimeEventKindDto::Show {
            value: RuntimeValueDto::Number(10)
        }
    ));

    assert_eq!(state.events[1].category, RuntimeEventCategoryDto::Output);
}

#[test]
fn visualization_state_contains_runtime_snapshots() {
    let statements = prepare("set(score, 10)\nset(score, 20)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.continue_execution();

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(state.snapshots.len(), 2);

    assert_eq!(
        state.snapshots[0].variables.get("score"),
        Some(&RuntimeValueDto::Number(10))
    );

    assert_eq!(
        state.snapshots[1].variables.get("score"),
        Some(&RuntimeValueDto::Number(20))
    );

    assert_eq!(state.snapshots[0].sequence, 1);
    assert_eq!(state.snapshots[1].sequence, 2);
}

#[test]
fn visualization_timeline_references_events_and_snapshots() {
    let statements = prepare("set(score, 10)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.continue_execution();

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(state.timeline.len(), 2);

    assert!(matches!(
        state.timeline[0].reference,
        TimelineReferenceDto::Event { event_sequence: 1 }
    ));

    assert!(matches!(
        state.timeline[1].reference,
        TimelineReferenceDto::Snapshot {
            snapshot_sequence: 1
        }
    ));
}

#[test]
fn visualization_state_serializes_to_json() {
    let statements = prepare("set(score, 42)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.continue_execution();

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    let json = serde_json::to_string(&state).expect("visualization state should serialize to JSON");

    let parsed: serde_json::Value =
        serde_json::from_str(&json).expect("serialized JSON should be valid");

    assert_eq!(
        parsed["schema_version"],
        serde_json::json!(VISUALIZATION_SCHEMA_VERSION)
    );

    assert_eq!(parsed["status"], serde_json::json!("completed"));
    assert_eq!(parsed["steps_executed"], serde_json::json!(2));
    assert_eq!(parsed["events"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["snapshots"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["timeline"].as_array().unwrap().len(), 4);
}

#[test]
fn visualization_state_round_trips_through_json() {
    let statements = prepare("set(score, 42)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.continue_execution();

    let original = RuntimeVisualizationState::from_live_debugger(&debugger);

    let json = serde_json::to_string(&original).expect("visualization state should serialize");

    let restored: RuntimeVisualizationState =
        serde_json::from_str(&json).expect("visualization state should deserialize");

    assert_eq!(restored, original);
}

#[test]
fn visualization_json_uses_deterministic_snapshot_variable_order() {
    let statements = prepare("set(zebra, 1)\nset(apple, 2)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    debugger.continue_execution();

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    let json = serde_json::to_value(&state).expect("visualization state should serialize");

    let variables = json["snapshots"][1]["variables"]
        .as_object()
        .expect("snapshot variables should be a JSON object");

    let names: Vec<&str> = variables.keys().map(String::as_str).collect();

    assert_eq!(names, vec!["apple", "zebra"]);
}

#[test]
fn visualization_preserves_condition_evaluation_and_branch_events() {
    let statements = prepare("if(5 > 3)\n    show(1)\nelse\n    show(0)\nend");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert!(state.events.iter().any(|event| {
        event.category == RuntimeEventCategoryDto::Condition
            && matches!(
                event.kind,
                RuntimeEventKindDto::ConditionEvaluated { result: true }
            )
    }));

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::Show {
                value: RuntimeValueDto::Number(1)
            }
        )
    }));

    assert!(!state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::Show {
                value: RuntimeValueDto::Number(0)
            }
        )
    }));
}

#[test]
fn visualization_preserves_repeat_loop_lifecycle() {
    let statements = prepare("repeat(2)\n    show(1)\nend");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert!(
        state
            .events
            .iter()
            .any(|event| { matches!(event.kind, RuntimeEventKindDto::LoopStarted { count: 2 }) })
    );

    assert_eq!(
        state
            .events
            .iter()
            .filter(|event| { matches!(event.kind, RuntimeEventKindDto::LoopIteration { .. }) })
            .count(),
        2
    );

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::LoopEnded { completed: true }
        )
    }));

    assert!(state.events.iter().all(|event| {
        event.category == RuntimeEventCategoryDto::Loop
            || matches!(event.kind, RuntimeEventKindDto::Show { .. })
    }));
}

#[test]
fn visualization_preserves_while_loop_lifecycle() {
    let statements =
        prepare("set(counter, 0)\nwhile(counter < 2)\n    set(counter, counter + 1)\nend");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert!(
        state
            .events
            .iter()
            .any(|event| { matches!(event.kind, RuntimeEventKindDto::WhileStarted) })
    );

    assert_eq!(
        state
            .events
            .iter()
            .filter(|event| { matches!(event.kind, RuntimeEventKindDto::WhileIteration { .. }) })
            .count(),
        2
    );

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::WhileEnded { completed: true }
        )
    }));
}

#[test]
fn visualization_preserves_function_definition_call_and_return() {
    let statements = prepare("define(calculate)\n    return(10)\nend\nset(answer, calculate())");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::FunctionDefined { ref name } if name == "calculate"
        )
    }));

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::FunctionCalled { ref name } if name == "calculate"
        )
    }));

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::FunctionReturned {
                ref name,
                value: RuntimeValueDto::Number(10)
            } if name == "calculate"
        )
    }));

    assert!(state.events.iter().any(|event| {
        matches!(
            event.kind,
            RuntimeEventKindDto::FunctionEnded { ref name } if name == "calculate"
        )
    }));

    assert!(state.snapshots.iter().any(|snapshot| {
        snapshot.scope
            == ExecutionScopeDto::Function {
                name: "calculate".to_string(),
            }
    }));
}

#[test]
fn visualization_preserves_movement_direction_and_distance() {
    let statements =
        prepare("move(\"up\", 1)\nmove(\"down\", 2)\nmove(\"left\", 3)\nmove(\"right\", 4)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    let movements: Vec<_> = state
        .events
        .iter()
        .filter_map(|event| match event.kind {
            RuntimeEventKindDto::Move {
                direction,
                distance,
            } => Some((direction, distance)),
            _ => None,
        })
        .collect();

    assert_eq!(
        movements,
        vec![
            (DirectionDto::Up, 1),
            (DirectionDto::Down, 2),
            (DirectionDto::Left, 3),
            (DirectionDto::Right, 4),
        ]
    );

    assert!(
        state
            .events
            .iter()
            .filter(|event| { matches!(event.kind, RuntimeEventKindDto::Move { .. }) })
            .all(|event| event.category == RuntimeEventCategoryDto::World)
    );
}

#[test]
fn visualization_preserves_runtime_error_and_source_location() {
    let statements = prepare("set(score, 100)\nset(result, score / 0)\nshow(result)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_until_terminal(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(state.status, RuntimeStatusDto::Failed);

    let error = state.error.expect("runtime error should be exported");

    assert!(
        error.message.contains("Division by zero"),
        "unexpected runtime error: {}",
        error.message
    );

    let location = error
        .location
        .expect("runtime error should preserve its source location");

    assert_eq!(location.line, 2);
    assert!(location.column > 0);

    assert_eq!(
        state
            .events
            .iter()
            .filter(|event| { matches!(event.kind, RuntimeEventKindDto::VariableCreated { .. }) })
            .count(),
        1
    );
}

#[test]
fn visualization_preserves_event_source_locations() {
    let statements = prepare("set(score, 10)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    assert_eq!(
        state.events[0].location,
        Some(SourceLocationDto { line: 1, column: 1 })
    );

    assert_eq!(
        state.events[1].location,
        Some(SourceLocationDto { line: 2, column: 1 })
    );
}

#[test]
fn visualization_event_sequences_are_ordered() {
    let statements = prepare("set(score, 10)\nshow(score)\nset(score, 20)\nshow(score)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_to_completion(&mut debugger);

    let state = RuntimeVisualizationState::from_live_debugger(&debugger);

    let sequences: Vec<usize> = state.events.iter().map(|event| event.sequence).collect();

    assert_eq!(sequences, (1..=state.events.len()).collect::<Vec<_>>());

    let timeline_event_sequences: Vec<usize> = state
        .timeline
        .iter()
        .filter_map(|entry| match entry.reference {
            TimelineReferenceDto::Event { event_sequence } => Some(event_sequence),
            TimelineReferenceDto::Snapshot { .. } => None,
        })
        .collect();

    assert_eq!(timeline_event_sequences, sequences);
}

#[test]
fn visualization_runtime_error_round_trips_through_json() {
    let statements = prepare("set(result, 10 / 0)");
    let mut debugger = LiveDebuggerSession::new(&statements);

    run_until_terminal(&mut debugger);

    let original = RuntimeVisualizationState::from_live_debugger(&debugger);

    let json =
        serde_json::to_string(&original).expect("failed visualization state should serialize");

    let restored: RuntimeVisualizationState =
        serde_json::from_str(&json).expect("failed visualization state should deserialize");

    assert_eq!(restored, original);

    assert_eq!(restored.status, RuntimeStatusDto::Failed);
    assert!(restored.error.is_some());
}

#[test]
fn visualization_runtime_error_dto_can_represent_missing_location() {
    let error = RuntimeErrorDto {
        message: "Example runtime error".to_string(),
        location: None,
    };

    let json = serde_json::to_string(&error).expect("error DTO should serialize");

    let restored: RuntimeErrorDto =
        serde_json::from_str(&json).expect("error DTO should deserialize");

    assert_eq!(restored, error);
}
