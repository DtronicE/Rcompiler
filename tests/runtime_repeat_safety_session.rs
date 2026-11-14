use rcompiler::{RuntimeSession, RuntimeSessionStatus, compile};

#[test]
fn empty_repeat_loop_yields_after_each_iteration() {
    let statements = compile(
        "repeat(1000000000)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    let previous_steps = session.steps_executed();
    let previous_actions = session.actions().len();
    let previous_snapshots = session.snapshots().len();

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    assert_eq!(session.steps_executed(), previous_steps + 1);
    assert_eq!(session.actions().len(), previous_actions + 1);
    assert_eq!(session.snapshots().len(), previous_snapshots + 1);
}

#[test]
fn empty_repeat_loop_stops_at_execution_limit() {
    let statements = compile(
        "repeat(1000000000)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    while !session.status().is_terminal() {
        session.step();
    }

    assert_eq!(session.status(), RuntimeSessionStatus::Failed);
    assert_eq!(session.steps_executed(), 100_000);

    let error = session
        .error()
        .expect("Execution limit should produce a runtime error");

    assert_eq!(
        error.message,
        "Execution stopped: maximum execution steps exceeded"
    );

    assert_eq!(session.step(), RuntimeSessionStatus::Failed);
    assert_eq!(session.steps_executed(), 100_000);
}
