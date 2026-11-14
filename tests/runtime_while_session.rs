use rcompiler::evaluator::{GameAction, Value};
use rcompiler::{RuntimeFrameKind, RuntimeSession, RuntimeSessionStatus, compile};

fn unwrap_action(item: &GameAction) -> &GameAction {
    match item {
        GameAction::Located { action, .. } => action.as_ref(),
        other => other,
    }
}

#[test]
fn while_executes_incrementally_and_reevaluates_condition() {
    let statements = compile(
        "set(total, 0)\n\
         while(total < 3)\n\
             set(total, total + 1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(0)));

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::While { iteration: 1 }
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(1)));

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::While { iteration: 2 }
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(2)));

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::While { iteration: 3 }
    );

    // The third body execution makes the condition false.
    // The loop and the program therefore complete in this step.
    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(3)));
    assert_eq!(session.frame_count(), 1);

    assert_eq!(session.steps_executed(), 9);
}

#[test]
fn while_records_lifecycle_events_in_execution_order() {
    let statements = compile(
        "set(count, 0)\n\
         while(count < 2)\n\
             show(count)\n\
             set(count, count + 1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    let actions: Vec<&GameAction> = session.actions().iter().map(unwrap_action).collect();

    assert!(matches!(
        actions[0],
        GameAction::VariableCreated {
            name,
            value: Value::Number(0)
        } if name == "count"
    ));
    assert!(matches!(actions[1], GameAction::WhileStarted));
    assert!(matches!(
        actions[2],
        GameAction::WhileIteration { iteration: 1 }
    ));
    assert!(matches!(
        actions[3],
        GameAction::Show {
            value: Value::Number(0)
        }
    ));
    assert!(matches!(
        actions[4],
        GameAction::VariableUpdated {
            name,
            value: Value::Number(1)
        } if name == "count"
    ));
    assert!(matches!(
        actions[5],
        GameAction::WhileIteration { iteration: 2 }
    ));
    assert!(matches!(
        actions[6],
        GameAction::Show {
            value: Value::Number(1)
        }
    ));
    assert!(matches!(
        actions[7],
        GameAction::VariableUpdated {
            name,
            value: Value::Number(2)
        } if name == "count"
    ));
    assert!(matches!(
        actions[8],
        GameAction::WhileEnded { completed: true }
    ));
}

#[test]
fn false_initial_condition_skips_body() {
    let statements = compile(
        "set(total, 0)\n\
         while(total > 0)\n\
             set(total, 100)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.step(), RuntimeSessionStatus::Completed);

    assert_eq!(session.get_variable("total"), Some(&Value::Number(0)));
    assert_eq!(session.frame_count(), 1);

    let actions: Vec<&GameAction> = session.actions().iter().map(unwrap_action).collect();

    assert!(matches!(actions[1], GameAction::WhileStarted));
    assert!(matches!(
        actions[2],
        GameAction::WhileEnded { completed: true }
    ));

    assert!(
        !actions
            .iter()
            .any(|item| matches!(item, GameAction::WhileIteration { .. }))
    );
}

#[test]
fn while_captures_snapshot_at_each_iteration_boundary() {
    let statements = compile(
        "set(total, 0)\n\
         while(total < 2)\n\
             set(total, total + 1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    let iteration_snapshots: Vec<_> = session
        .snapshots()
        .iter()
        .filter(|snapshot| {
            snapshot
                .location
                .as_ref()
                .is_some_and(|location| location.line == 2)
        })
        .collect();

    assert_eq!(iteration_snapshots.len(), 2);

    assert_eq!(
        iteration_snapshots[0].variables.get("total"),
        Some(&Value::Number(0))
    );

    assert_eq!(
        iteration_snapshots[1].variables.get("total"),
        Some(&Value::Number(1))
    );
}

#[test]
fn execution_returns_to_parent_after_while_finishes() {
    let statements = compile(
        "set(count, 0)\n\
         while(count < 1)\n\
             set(count, count + 1)\n\
         end\n\
         set(done, true)\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("count"), Some(&Value::Number(1)));
    assert_eq!(session.frame_count(), 1);
    assert!(session.get_variable("done").is_none());

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("done"), Some(&Value::Boolean(true)));
}

#[test]
fn nested_while_loops_execute_independently() {
    let statements = compile(
        "set(total, 0)\n\
         set(outer, 0)\n\
         while(outer < 2)\n\
             set(inner, 0)\n\
             while(inner < 2)\n\
                 set(total, total + 1)\n\
                 set(inner, inner + 1)\n\
             end\n\
             set(outer, outer + 1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);
    let mut safety_counter = 0;

    while !session.is_finished() {
        session.step();
        safety_counter += 1;
        assert!(safety_counter < 30, "Execution did not terminate");
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(4)));
    assert_eq!(session.get_variable("outer"), Some(&Value::Number(2)));
    assert_eq!(session.frame_count(), 1);

    let iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(unwrap_action(item), GameAction::WhileIteration { .. }))
        .count();

    assert_eq!(iterations, 6);
}

#[test]
fn while_inside_repeat_preserves_both_loop_states() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(2)\n\
             set(inner, 0)\n\
             while(inner < 2)\n\
                 set(total, total + 1)\n\
                 set(inner, inner + 1)\n\
             end\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);
    let mut safety_counter = 0;

    while !session.is_finished() {
        session.step();
        safety_counter += 1;
        assert!(safety_counter < 30, "Execution did not terminate");
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(4)));

    let repeat_iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(unwrap_action(item), GameAction::LoopIteration { .. }))
        .count();

    let while_iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(unwrap_action(item), GameAction::WhileIteration { .. }))
        .count();

    assert_eq!(repeat_iterations, 2);
    assert_eq!(while_iterations, 4);
}

#[test]
fn non_boolean_while_condition_fails_with_source_location() {
    let statements = compile(
        "set(count, 1)\n\
         while(count)\n\
             show(count)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.step(), RuntimeSessionStatus::Failed);

    let error = session.error().expect("Runtime error should exist");

    assert_eq!(error.message, "While condition must be a Boolean value");
    assert!(error.location.is_some());
    assert_eq!(session.frame_count(), 1);
}
