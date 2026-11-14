use rcompiler::evaluator::Value;
use rcompiler::{RuntimeFrameKind, RuntimeSession, RuntimeSessionStatus, compile};

#[test]
fn conditional_inside_repeat_executes_each_iteration() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(3)\n\
             if(total < 2)\n\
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
    assert_eq!(session.get_variable("total"), Some(&Value::Number(2)));
    assert_eq!(session.frame_count(), 1);
}

#[test]
fn repeat_inside_conditional_executes_incrementally() {
    let statements = compile(
        "set(total, 0)\n\
         if(true)\n\
             repeat(3)\n\
                 set(total, total + 1)\n\
             end\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Branch
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    assert_eq!(
        session.current_frame().unwrap().kind(),
        &RuntimeFrameKind::Repeat {
            count: 3,
            iteration: 1
        }
    );

    let mut safety_counter = 0;

    while !session.is_finished() {
        session.step();
        safety_counter += 1;
        assert!(safety_counter < 20, "Execution did not terminate");
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
    assert_eq!(session.get_variable("total"), Some(&Value::Number(3)));
    assert_eq!(session.frame_count(), 1);
}

#[test]
fn nested_conditionals_inside_nested_repeats_preserve_execution_state() {
    let statements = compile(
        "set(total, 0)\n\
         repeat(2)\n\
             repeat(2)\n\
                 if(true)\n\
                     set(total, total + 1)\n\
                 end\n\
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
    assert_eq!(session.frame_count(), 1);
}

#[test]
fn mixed_control_flow_preserves_iteration_event_counts() {
    let statements = compile(
        "repeat(2)\n\
             if(true)\n\
                 show(1)\n\
             end\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.is_finished() {
        session.step();
    }

    let iterations = session
        .actions()
        .iter()
        .filter(|item| matches!(
            item,
            rcompiler::evaluator::GameAction::Located { action, .. }
                if matches!(action.as_ref(), rcompiler::evaluator::GameAction::LoopIteration { .. })
        ))
        .count();

    let conditions = session
        .actions()
        .iter()
        .filter(|item| matches!(
            item,
            rcompiler::evaluator::GameAction::Located { action, .. }
                if matches!(action.as_ref(), rcompiler::evaluator::GameAction::ConditionEvaluated { result: true })
        ))
        .count();

    let outputs = session
        .actions()
        .iter()
        .filter(|item| matches!(
            item,
            rcompiler::evaluator::GameAction::Located { action, .. }
                if matches!(action.as_ref(), rcompiler::evaluator::GameAction::Show { value: Value::Number(1) })
        ))
        .count();

    assert_eq!(iterations, 2);
    assert_eq!(conditions, 2);
    assert_eq!(outputs, 2);
}
