use rcompiler::evaluator::{GameAction, Value};
use rcompiler::{ExecutionScope, RuntimeSession, RuntimeSessionStatus, compile};

fn prepare(source: &str) -> Vec<rcompiler::parser::Statement> {
    compile(source).expect("Program should compile")
}

fn run_to_completion(session: &mut RuntimeSession) {
    for _ in 0..100 {
        if session.is_finished() {
            return;
        }

        session.step();
    }

    panic!("Runtime session did not finish within 100 steps");
}

fn action_matches(action: &GameAction, predicate: impl FnOnce(&GameAction) -> bool) -> bool {
    match action {
        GameAction::Located { action, .. } => predicate(action),
        other => predicate(other),
    }
}

#[test]
fn function_return_records_returned_value_and_end_events() {
    let statements = prepare(
        "define(get_value)\n\
            return(42)\n\
        end\n\
        get_value()",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);

    assert!(session.actions().iter().any(|action| {
        action_matches(action, |inner| {
            matches!(
                inner,
                GameAction::FunctionReturned {
                    name,
                    value: Value::Number(42)
                } if name == "get_value"
            )
        })
    }));

    assert_eq!(
        session
            .actions()
            .iter()
            .filter(|action| {
                action_matches(action, |inner| {
                    matches!(
                        inner,
                        GameAction::FunctionEnded { name } if name == "get_value"
                    )
                })
            })
            .count(),
        1
    );
}

#[test]
fn return_stops_remaining_function_statements() {
    let statements = prepare(
        "define(work)\n\
            return(7)\n\
            show(999)\n\
        end\n\
        work()\n\
        show(\"caller resumed\")",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(!session.actions().iter().any(|action| {
        action_matches(action, |inner| {
            matches!(
                inner,
                GameAction::Show {
                    value: Value::Number(999)
                }
            )
        })
    }));

    assert!(session.actions().iter().any(|action| {
        action_matches(action, |inner| {
            matches!(
                inner,
                GameAction::Show {
                    value: Value::String(value)
                } if value == "caller resumed"
            )
        })
    }));
}

#[test]
fn return_unwinds_repeat_with_incomplete_loop_event() {
    let statements = prepare(
        "define(work)\n\
            repeat(3)\n\
                return(7)\n\
            end\n\
            show(999)\n\
        end\n\
        work()",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(session.actions().iter().any(|action| {
        action_matches(action, |inner| {
            matches!(inner, GameAction::LoopEnded { completed: false })
        })
    }));

    assert!(!session.actions().iter().any(|action| {
        action_matches(action, |inner| {
            matches!(
                inner,
                GameAction::Show {
                    value: Value::Number(999)
                }
            )
        })
    }));
}

#[test]
fn return_unwinds_nested_repeat_and_while_in_order() {
    let statements = prepare(
        "set(flag, true)\n\
        define(work)\n\
            while(flag)\n\
                repeat(2)\n\
                    return(7)\n\
                end\n\
            end\n\
            show(999)\n\
        end\n\
        work()",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    let loop_end = session.actions().iter().position(|action| {
        action_matches(action, |inner| {
            matches!(inner, GameAction::LoopEnded { completed: false })
        })
    });

    let while_end = session.actions().iter().position(|action| {
        action_matches(action, |inner| {
            matches!(inner, GameAction::WhileEnded { completed: false })
        })
    });

    let function_returned = session.actions().iter().position(|action| {
        action_matches(action, |inner| {
            matches!(
                inner,
                GameAction::FunctionReturned {
                    name,
                    value: Value::Number(7)
                } if name == "work"
            )
        })
    });

    assert!(loop_end.is_some(), "Repeat should end as incomplete");
    assert!(while_end.is_some(), "While should end as incomplete");
    assert!(function_returned.is_some(), "Function should return");

    assert!(loop_end.unwrap() < while_end.unwrap());
    assert!(while_end.unwrap() < function_returned.unwrap());
}

#[test]
fn return_captures_final_function_scope_snapshot() {
    let statements = prepare(
        "define(work)\n\
            set(local, 70)\n\
            return(local)\n\
        end\n\
        work()",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(session.snapshots().iter().any(|snapshot| {
        matches!(
            &snapshot.scope,
            ExecutionScope::Function { name } if name == "work"
        ) && snapshot.variables.get("local") == Some(&Value::Number(70))
    }));

    assert!(!session.has_variable("local"));
}

#[test]
fn caller_resumes_after_function_returns() {
    let statements = prepare(
        "define(work)\n\
            return(10)\n\
        end\n\
        work()\n\
        set(done, true)",
    );

    let mut session = RuntimeSession::new(&statements);

    run_to_completion(&mut session);

    assert_eq!(session.get_variable("done"), Some(&Value::Boolean(true)));

    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
}

#[test]
fn return_events_follow_loop_unwinding_events() {
    let statements = prepare(
        "define(work)\n\
            repeat(2)\n\
                return(5)\n\
            end\n\
        end\n\
        work()",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    let loop_end = session.actions().iter().position(|action| {
        action_matches(action, |inner| {
            matches!(inner, GameAction::LoopEnded { completed: false })
        })
    });

    let returned = session.actions().iter().position(|action| {
        action_matches(
            action,
            |inner| matches!(inner, GameAction::FunctionReturned { name, .. } if name == "work"),
        )
    });

    let ended = session.actions().iter().position(|action| {
        action_matches(
            action,
            |inner| matches!(inner, GameAction::FunctionEnded { name } if name == "work"),
        )
    });

    assert!(loop_end.unwrap() < returned.unwrap());
    assert!(returned.unwrap() < ended.unwrap());
}
