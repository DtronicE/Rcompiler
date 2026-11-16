use rcompiler::evaluator::Value;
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

#[test]
fn constant_initializer_can_call_a_function() {
    let statements = prepare(
        "
        define(double, x)
            return(x * 2)
        end

        const(ANSWER, double(21))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("ANSWER"), Some(&Value::Number(42)));
}

#[test]
fn constant_initializer_supports_nested_function_calls() {
    let statements = prepare(
        "
        define(add_one, x)
            return(x + 1)
        end

        define(double, x)
            return(x * 2)
        end

        const(ANSWER, double(add_one(20)))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("ANSWER"), Some(&Value::Number(42)));
}

#[test]
fn constant_initializer_supports_multiple_function_calls() {
    let statements = prepare(
        "
        define(add, a, b)
            return(a + b)
        end

        define(double, x)
            return(x * 2)
        end

        const(ANSWER, add(double(10), double(11)))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert_eq!(session.get_variable("ANSWER"), Some(&Value::Number(42)));
}
