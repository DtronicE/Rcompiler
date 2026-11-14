use rcompiler::{RuntimeSession, RuntimeSessionStatus, compile};

#[test]
fn infinite_empty_while_loop_stops_at_execution_limit() {
    let statements = compile(
        "while(true)\n\
         end\n",
    )
    .expect("Program should compile");

    let mut session = RuntimeSession::new(&statements);

    // Execute the while statement and its initial condition.
    assert_eq!(session.step(), RuntimeSessionStatus::Paused);

    // Each subsequent step must process only one condition evaluation.
    let previous_steps = session.steps_executed();

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.steps_executed(), previous_steps + 1);

    // Continue until the execution limit is reached.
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

    assert_eq!(
        error.location.as_ref().map(|location| location.line),
        Some(1)
    );

    // A failed session must remain terminal.
    assert_eq!(session.step(), RuntimeSessionStatus::Failed);
    assert_eq!(session.steps_executed(), 100_000);
}
