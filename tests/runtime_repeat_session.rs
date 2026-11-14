use rcompiler::evaluator::{GameAction, Value};
use rcompiler::{RuntimeFrameKind, RuntimeSession, RuntimeSessionStatus, compile};

fn unwrap_action(item: &GameAction) -> &GameAction {
    match item {
        GameAction::Located { action, .. } => action.as_ref(),
        other => other,
    }
}

#[test]
fn repeat_executes_each_iteration_incrementally() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(3)\n\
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
        &RuntimeFrameKind::Repeat {
            count: 3,
            iteration: 1
        }
    );

    assert_eq!(session.get_variable("total"), Some(&Value::Number(0)));

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(1)));

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Repeat {
            count: 3,
            iteration: 2
        }
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(2)));

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Repeat {
            count: 3,
            iteration: 3
        }
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(3)));
    assert_eq!(session.frame_count(), 1);

    // Three body executions and two iteration transitions,
    // in addition to the initial set and repeat statements.
    assert_eq!(session.steps_executed(), 7);
}

#[test]
fn repeat_records_loop_lifecycle_events_in_order() {
    let statements = compile(
        "repeat(2)\n\
             show(10)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    let actions: Vec<&GameAction> = session.actions().iter().map(unwrap_action).collect();

    assert_eq!(actions.len(), 6);
    assert!(matches!(actions[0], GameAction::LoopStarted { count: 2 }));
    assert!(matches!(
        actions[1],
        GameAction::LoopIteration {
            iteration: 1,
            total: 2
        }
    ));
    assert!(matches!(
        actions[2],
        GameAction::Show {
            value: Value::Number(10)
        }
    ));
    assert!(matches!(
        actions[3],
        GameAction::LoopIteration {
            iteration: 2,
            total: 2
        }
    ));
    assert!(matches!(
        actions[4],
        GameAction::Show {
            value: Value::Number(10)
        }
    ));
    assert!(matches!(
        actions[5],
        GameAction::LoopEnded { completed: true }
    ));
}

#[test]
fn repeat_evaluates_its_count_only_once() {
    let statements = compile(
        "set(count, 2)\n\
         repeat(count)\n\
             set(count, count + 1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    assert_eq!(session.get_variable("count"), Some(&Value::Number(4)));

    let iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(unwrap_action(item), GameAction::LoopIteration { .. }))
        .count();

    assert_eq!(iterations, 2);
}

#[test]
fn zero_count_completes_without_executing_body() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(0)\n\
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

    assert!(matches!(actions[1], GameAction::LoopStarted { count: 0 }));
    assert!(matches!(
        actions[2],
        GameAction::LoopEnded { completed: true }
    ));

    assert!(
        !actions
            .iter()
            .any(|item| matches!(item, GameAction::LoopIteration { .. }))
    );
}

#[test]
fn repeat_captures_snapshot_at_each_iteration_boundary() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(2)\n\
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
fn execution_returns_to_parent_after_repeat_finishes() {
    let statements = compile(
        "repeat(2)\n\
             show(1)\n\
         end\n\
         set(done, true)\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 2);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Repeat {
            count: 2,
            iteration: 2
        }
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.frame_count(), 1);
    assert!(session.get_variable("done").is_none());

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);

    assert_eq!(session.get_variable("done"), Some(&Value::Boolean(true)));
}

#[test]
fn nested_repeat_loops_execute_independently() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(2)\n\
             repeat(2)\n\
                 set(total, total + 1)\n\
             end\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    let mut safety_counter = 0;

    while !session.is_finished() {
        session.step();
        safety_counter += 1;
        assert!(safety_counter < 20, "Execution did not terminate");
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(4)));
    assert_eq!(session.frame_count(), 1);

    let iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(unwrap_action(item), GameAction::LoopIteration { .. }))
        .count();

    assert_eq!(iterations, 6);
}

#[test]
fn negative_repeat_count_fails_with_source_location() {
    let statements = compile(
        "repeat(0 - 1)\n\
             show(1)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Failed);

    let error = session.error().expect("Runtime error should exist");

    assert_eq!(error.message, "Repeat count cannot be negative");
    assert!(error.location.is_some());

    assert_eq!(session.steps_executed(), 1);
    assert!(session.actions().is_empty());
    assert!(session.snapshots().is_empty());
}
