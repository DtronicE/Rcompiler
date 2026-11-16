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
                panic!("Runtime failed: {:?}", session.error())
            }
            RuntimeSessionStatus::Stopped => {
                panic!("Runtime unexpectedly stopped")
            }
            _ => {
                session.step();
            }
        }
    }

    panic!("Runtime did not complete within the expected number of steps");
}

fn shown_values(session: &RuntimeSession) -> Vec<Value> {
    session
        .actions()
        .iter()
        .filter_map(|action| {
            let action = match action {
                GameAction::Located { action, .. } => action,
                action => action,
            };

            match action {
                GameAction::Show { value } => Some(value.clone()),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn statement_function_arguments_can_call_other_functions() {
    let statements = prepare(
        "
        define(double, x)
            return(x * 2)
        end

        define(show_value, x)
            show(x)
        end

        show_value(double(21))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(shown_values(&session), vec![Value::Number(42)]);
}

#[test]
fn statement_function_arguments_support_nested_calls_and_multiple_arguments() {
    let statements = prepare(
        "
        define(add, a, b)
            return(a + b)
        end

        define(triple, x)
            return(x * 3)
        end

        define(show_value, x)
            show(x)
        end

        show_value(add(triple(10), triple(4)))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(shown_values(&session), vec![Value::Number(42)]);
}

#[test]
fn statement_function_arguments_are_evaluated_left_to_right() {
    let statements = prepare(
        "
        define(first)
            show(\"first\")
            return(20)
        end

        define(second)
            show(\"second\")
            return(22)
        end

        define(combine, a, b)
            show(a + b)
        end

        combine(first(), second())
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(
        shown_values(&session),
        vec![
            Value::String("first".to_string()),
            Value::String("second".to_string()),
            Value::Number(42),
        ]
    );
}
