use rcompiler::evaluator::{GameAction, Value};
use rcompiler::{ExecutionScope, RuntimeFrameKind, RuntimeSession, RuntimeSessionStatus, compile};

#[test]
fn new_session_starts_in_ready_state() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let session = RuntimeSession::new(&statements);

    assert_eq!(session.status(), RuntimeSessionStatus::Ready);
    assert!(!session.is_finished());
}

#[test]
fn new_session_creates_initial_program_frame() {
    let statements = compile("set(score, 10)\nshow(score)").expect("Program should compile");

    let session = RuntimeSession::new(&statements);

    assert_eq!(session.frame_count(), 1);

    let frame = session.current_frame().expect("Program frame should exist");

    assert_eq!(frame.kind(), &RuntimeFrameKind::Program);
    assert_eq!(frame.statement_count(), 2);
    assert_eq!(frame.next_statement_index(), 0);
    assert_eq!(frame.call_depth(), 0);
    assert_eq!(frame.scope(), &ExecutionScope::Global);
    assert!(!frame.is_exhausted());
}

#[test]
fn new_session_does_not_execute_statements() {
    let statements = compile("set(score, 10)\nshow(score)").expect("Program should compile");

    let session = RuntimeSession::new(&statements);

    assert!(session.variables().is_empty());
    assert_eq!(session.variable_count(), 0);
    assert!(session.actions().is_empty());
    assert!(session.snapshots().is_empty());
    assert_eq!(session.steps_executed(), 0);
}

#[test]
fn new_session_preserves_the_program_statement_count() {
    let statements =
        compile("set(score, 10)\nset(score, 20)\nshow(score)").expect("Program should compile");

    let session = RuntimeSession::new(&statements);

    let frame = session.current_frame().expect("Program frame should exist");

    assert_eq!(frame.statement_count(), statements.len());
}

#[test]
fn empty_program_creates_an_empty_program_frame() {
    let statements = compile("").expect("Empty program should compile");
    let session = RuntimeSession::new(&statements);

    assert_eq!(session.status(), RuntimeSessionStatus::Ready);
    assert_eq!(session.frame_count(), 1);

    let frame = session.current_frame().expect("Program frame should exist");

    assert_eq!(frame.kind(), &RuntimeFrameKind::Program);
    assert_eq!(frame.statement_count(), 0);
    assert_eq!(frame.next_statement_index(), 0);
    assert!(frame.is_exhausted());
}

#[test]
fn terminal_statuses_are_identified_correctly() {
    assert!(!RuntimeSessionStatus::Ready.is_terminal());
    assert!(!RuntimeSessionStatus::Running.is_terminal());
    assert!(!RuntimeSessionStatus::Paused.is_terminal());

    assert!(RuntimeSessionStatus::Completed.is_terminal());
    assert!(RuntimeSessionStatus::Stopped.is_terminal());
    assert!(RuntimeSessionStatus::Failed.is_terminal());
}

#[test]
fn new_session_has_no_error_or_current_location() {
    let statements = compile("show(10)").expect("Program should compile");
    let session = RuntimeSession::new(&statements);

    assert!(session.error().is_none());
    assert!(session.current_location().is_none());
    assert_eq!(session.current_scope(), Some(&ExecutionScope::Global));
}

#[test]
fn session_exposes_empty_runtime_state_without_mutable_access() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let session = RuntimeSession::new(&statements);

    assert!(session.constants().is_empty());
    assert!(session.get_variable("score").is_none());
    assert!(!session.has_variable("score"));
    assert!(!session.is_constant("score"));
}

#[test]
fn step_executes_exactly_one_statement_and_pauses() {
    let statements = compile("set(score, 10)\nset(score, 20)").expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    let status = session.step();

    assert_eq!(status, RuntimeSessionStatus::Paused);
    assert_eq!(session.status(), RuntimeSessionStatus::Paused);
    assert_eq!(session.steps_executed(), 1);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(10)));

    let frame = session.current_frame().expect("Program frame should exist");
    assert_eq!(frame.next_statement_index(), 1);

    assert_eq!(session.actions().len(), 1);
    assert_eq!(session.snapshots().len(), 1);
}

#[test]
fn step_records_variable_creation_action() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let mut session = RuntimeSession::new(&statements);

    session.step();

    assert_eq!(session.actions().len(), 1);

    match &session.actions()[0] {
        GameAction::Located { action, .. } => match action.as_ref() {
            GameAction::VariableCreated { name, value } => {
                assert_eq!(name, "score");
                assert_eq!(value, &Value::Number(10));
            }
            other => panic!("Expected variable creation action, got {other:?}"),
        },
        other => panic!("Expected located action, got {other:?}"),
    }
}

#[test]
fn step_captures_runtime_snapshot_after_statement() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let mut session = RuntimeSession::new(&statements);

    session.step();

    assert_eq!(session.snapshots().len(), 1);

    let snapshot = &session.snapshots()[0];

    assert_eq!(snapshot.sequence, 1);
    assert_eq!(snapshot.after_event_sequence, 1);
    assert_eq!(snapshot.variables.get("score"), Some(&Value::Number(10)));
    assert_eq!(snapshot.scope, ExecutionScope::Global);
    assert!(snapshot.location.is_some());
}

#[test]
fn consecutive_steps_execute_statements_in_order() {
    let statements = compile("set(score, 10)\nset(score, 20)").expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(10)));
    assert_eq!(session.steps_executed(), 1);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(20)));
    assert_eq!(session.steps_executed(), 2);

    assert_eq!(session.actions().len(), 2);
    assert_eq!(session.snapshots().len(), 2);
}

#[test]
fn final_statement_completes_the_session() {
    let statements = compile("show(42)").expect("Program should compile");
    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert!(session.is_finished());
    assert_eq!(session.steps_executed(), 1);
    assert_eq!(session.actions().len(), 1);
    assert_eq!(session.snapshots().len(), 1);
}

#[test]
fn completed_session_does_not_execute_more_statements() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);

    let steps_before = session.steps_executed();
    let actions_before = session.actions().len();
    let snapshots_before = session.snapshots().len();

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);

    assert_eq!(session.steps_executed(), steps_before);
    assert_eq!(session.actions().len(), actions_before);
    assert_eq!(session.snapshots().len(), snapshots_before);
}

#[test]
fn stepping_preserves_global_scope() {
    let statements = compile("set(score, 10)").expect("Program should compile");
    let mut session = RuntimeSession::new(&statements);

    session.step();

    assert_eq!(session.current_scope(), Some(&ExecutionScope::Global));
    assert_eq!(session.snapshots()[0].scope, ExecutionScope::Global);
}

#[test]
fn stepping_updates_an_existing_variable() {
    let statements = compile("set(score, 10)\nset(score, 25)").expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    session.step();
    assert_eq!(session.get_variable("score"), Some(&Value::Number(10)));

    session.step();
    assert_eq!(session.get_variable("score"), Some(&Value::Number(25)));

    match &session.actions()[1] {
        GameAction::Located { action, .. } => match action.as_ref() {
            GameAction::VariableUpdated { name, value } => {
                assert_eq!(name, "score");
                assert_eq!(value, &Value::Number(25));
            }
            other => panic!("Expected variable update action, got {other:?}"),
        },
        other => panic!("Expected located action, got {other:?}"),
    }
}

// ------------------------------------------------------------
// Conditional execution tests
// ------------------------------------------------------------

#[test]
fn true_condition_executes_then_branch_incrementally() {
    let statements = compile(
        "if (true)\n\
            set(score, 10)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.steps_executed(), 1);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Branch
    );

    assert!(session.get_variable("score").is_none());

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.steps_executed(), 2);
    assert_eq!(session.frame_count(), 1);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(10)));
}

#[test]
fn false_condition_executes_else_branch() {
    let statements = compile(
        "if (false)\n\
            set(score, 10)\n\
        else\n\
            set(score, 20)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);
    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Branch
    );

    assert!(session.get_variable("score").is_none());

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(20)));
    assert_eq!(session.steps_executed(), 2);
}

#[test]
fn unselected_conditional_branch_is_never_executed() {
    let statements = compile(
        "if (true)\n\
            set(selected, 1)\n\
        else\n\
            set(unselected, 2)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    assert_eq!(session.get_variable("selected"), Some(&Value::Number(1)));
    assert!(session.get_variable("unselected").is_none());
}

#[test]
fn each_branch_statement_requires_a_separate_step() {
    let statements = compile(
        "if (true)\n\
            set(first, 1)\n\
            set(second, 2)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.steps_executed(), 1);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.steps_executed(), 2);
    assert_eq!(session.get_variable("first"), Some(&Value::Number(1)));
    assert!(session.get_variable("second").is_none());

    let frame = session.current_frame().unwrap();
    assert_eq!(frame.kind(), &RuntimeFrameKind::Branch);
    assert_eq!(frame.next_statement_index(), 1);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.steps_executed(), 3);
    assert_eq!(session.get_variable("second"), Some(&Value::Number(2)));
}

#[test]
fn nested_if_statements_create_nested_branch_frames() {
    let statements = compile(
        "if (true)\n\
            if (false)\n\
                set(score, 1)\n\
            else\n\
                set(score, 2)\n\
            end\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 3);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.frame_count(), 1);

    assert_eq!(session.get_variable("score"), Some(&Value::Number(2)));
    assert_eq!(session.steps_executed(), 3);
}

#[test]
fn execution_resumes_in_parent_after_branch_finishes() {
    let statements = compile(
        "if (true)\n\
            set(score, 10)\n\
        end\n\
        set(done, true)\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 1);
    assert_eq!(session.get_variable("score"), Some(&Value::Number(10)));
    assert!(session.get_variable("done").is_none());

    let parent = session.current_frame().unwrap();
    assert_eq!(parent.kind(), &RuntimeFrameKind::Program);
    assert_eq!(parent.next_statement_index(), 1);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("done"), Some(&Value::Boolean(true)));
    assert_eq!(session.steps_executed(), 3);
}

#[test]
fn empty_selected_branch_does_not_create_an_extra_frame() {
    let statements = compile(
        "if (true)\n\
        end\n\
        set(done, true)\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 1);
    assert!(session.get_variable("done").is_none());

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("done"), Some(&Value::Boolean(true)));
    assert_eq!(session.steps_executed(), 2);
}

#[test]
fn conditional_evaluation_records_condition_event() {
    let statements = compile(
        "if (true)\n\
            show(1)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    session.step();

    assert_eq!(session.actions().len(), 1);

    match &session.actions()[0] {
        GameAction::Located { action, .. } => match action.as_ref() {
            GameAction::ConditionEvaluated { result } => {
                assert!(*result);
            }
            other => panic!("Expected condition event, got {other:?}"),
        },
        other => panic!("Expected located condition event, got {other:?}"),
    }

    assert_eq!(session.snapshots().len(), 1);
    assert_eq!(session.snapshots()[0].after_event_sequence, 1);
}

#[test]
fn non_boolean_if_condition_fails_with_source_location() {
    let statements = compile(
        "if (1)\n\
            show(1)\n\
        end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Failed);

    let error = session.error().expect("Runtime error should exist");

    assert_eq!(error.message, "If condition must be a Boolean value");

    assert!(error.location.is_some());
    assert_eq!(session.steps_executed(), 1);
    assert!(session.actions().is_empty());
    assert!(session.snapshots().is_empty());
}
