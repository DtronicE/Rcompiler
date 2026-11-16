use rcompiler::evaluator::GameAction;
use rcompiler::parser::Direction;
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

fn contains_move(
    session: &RuntimeSession,
    expected_direction: Direction,
    expected_distance: i64,
) -> bool {
    session.actions().iter().any(|action| {
        let action = match action {
            GameAction::Located { action, .. } => action,
            action => action,
        };

        matches!(
            action,
            GameAction::Move { direction, distance }
                if *direction == expected_direction
                    && *distance == expected_distance
        )
    })
}

#[test]
fn movement_direction_can_be_returned_by_a_function() {
    let statements = prepare(
        "
        define(get_direction)
            return(\"right\")
        end

        move(get_direction(), 3)
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(contains_move(&session, Direction::Right, 3));
}

#[test]
fn movement_distance_can_be_returned_by_a_function() {
    let statements = prepare(
        "
        define(get_distance)
            return(5)
        end

        move(\"up\", get_distance())
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(contains_move(&session, Direction::Up, 5));
}

#[test]
fn nested_function_calls_can_supply_both_movement_arguments() {
    let statements = prepare(
        "
        define(get_direction)
            return(\"left\")
        end

        define(double, x)
            return(x * 2)
        end

        move(get_direction(), double(3))
        ",
    );

    let mut session = RuntimeSession::new(&statements);
    run_to_completion(&mut session);

    assert!(contains_move(&session, Direction::Left, 6));
}
