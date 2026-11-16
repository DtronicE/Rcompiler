use rcompiler::evaluator::{GameAction, Value};
use rcompiler::{RuntimeSession, RuntimeSessionStatus, compile};

fn prepare(source: &str) -> Vec<rcompiler::parser::Statement> {
    compile(source).expect("Program should compile")
}

fn run_to_completion(session: &mut RuntimeSession) {
    for _ in 0..200 {
        match session.status() {
            RuntimeSessionStatus::Completed => return,
            RuntimeSessionStatus::Failed => {
                panic!("Runtime failed: {:?}", session.error());
            }
            RuntimeSessionStatus::Stopped => {
                panic!("Runtime unexpectedly stopped");
            }
            _ => {
                session.step();
            }
        }
    }

    panic!("Runtime did not complete within the expected number of steps");
}

fn contains_action(session: &RuntimeSession, predicate: impl Fn(&GameAction) -> bool) -> bool {
    session.actions().iter().any(|action| match action {
        GameAction::Located { action, .. } => predicate(action),
        action => predicate(action),
    })
}

#[test]
fn function_call_can_be_used_as_assignment_expression() {
    let statements = prepare(
        "
        define(double, x)
            return(x * 2)
        end

        set(answer, double(21))
        show(answer)
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(42)));

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::Show {
            value: Value::Number(42)
        }
    )));
}

#[test]
fn function_call_can_be_part_of_a_binary_expression() {
    let statements = prepare(
        "
        define(add_one, x)
            return(x + 1)
        end

        define(double, x)
            return(x * 2)
        end

        set(answer, add_one(20) + double(10))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(41)));
}

#[test]
fn nested_function_calls_can_be_used_as_arguments() {
    let statements = prepare(
        "
        define(add_one, x)
            return(x + 1)
        end

        define(double, x)
            return(x * 2)
        end

        set(answer, double(add_one(20)))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(42)));
}

#[test]
fn function_calls_can_be_used_in_conditions() {
    let statements = prepare(
        "
        define(is_ready)
            return(true)
        end

        if(is_ready())
            set(answer, 42)
        else
            set(answer, 0)
        end
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(42)));

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::ConditionEvaluated { result: true }
    )));
}

#[test]
fn function_calls_work_inside_another_function() {
    let statements = prepare(
        "
        define(add_three, x)
            return(x + 3)
        end

        define(calculate, x)
            set(result, add_three(x))
            return(result)
        end

        set(answer, calculate(39))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(42)));
}

#[test]
fn function_call_without_return_value_fails_in_expression() {
    let statements = prepare(
        "
        define(no_result)
            set(value, 10)
        end

        set(answer, no_result())
        ",
    );

    let mut session = RuntimeSession::new(&statements);

    for _ in 0..100 {
        if session.status().is_terminal() {
            break;
        }

        session.step();
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Failed);

    let error = format!("{:?}", session.error());
    assert!(error.contains("did not return a value"));
}

#[test]
fn nested_expression_calls_record_function_lifecycle_events() {
    let statements = prepare(
        "
        define(inner, x)
            return(x + 1)
        end

        define(outer, x)
            return(inner(x) * 2)
        end

        set(answer, outer(20))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("answer"), Some(&Value::Number(42)));

    let called_names: Vec<&str> = session
        .actions()
        .iter()
        .filter_map(|action| {
            let action = match action {
                GameAction::Located { action, .. } => action.as_ref(),
                action => action,
            };

            match action {
                GameAction::FunctionCalled { name } => Some(name.as_str()),
                _ => None,
            }
        })
        .collect();

    assert_eq!(called_names, vec!["outer", "inner"]);
}

#[test]
fn function_call_can_be_used_inside_show_statement() {
    let statements = prepare(
        "
        define(double, x)
            return(x * 2)
        end

        show(double(21))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::Show {
            value: Value::Number(42)
        }
    )));
}

#[test]
fn function_call_can_be_used_as_repeat_count() {
    let statements = prepare(
        "
        define(get_count)
            return(3)
        end

        set(total, 0)

        repeat(get_count())
            set(total, total + 1)
        end
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("total"), Some(&Value::Number(3)));

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::LoopStarted { count: 3 }
    )));
}

#[test]
fn function_calls_can_be_used_in_while_conditions() {
    let statements = prepare(
        "
        set(counter, 0)

        define(should_continue)
            return(counter < 3)
        end

        while(should_continue())
            set(counter, counter + 1)
        end
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("counter"), Some(&Value::Number(3)));

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::WhileStarted
    )));

    assert!(contains_action(&session, |action| matches!(
        action,
        GameAction::WhileEnded { completed: true }
    )));
}
