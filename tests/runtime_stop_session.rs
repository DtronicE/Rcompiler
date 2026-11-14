use rcompiler::lexer::tokenize;
use rcompiler::parser::{Parser, Statement};
use rcompiler::runtime_session::{RuntimeSession, RuntimeSessionStatus};

fn prepare(source: &str) -> Vec<Statement> {
    let tokens = tokenize(source).expect("Lexer should successfully tokenize the program");

    let mut parser = Parser::new(&tokens);

    let statements = parser
        .parse()
        .expect("Parser should successfully parse the program");

    rcompiler::semantic::analyze(&statements).expect("Semantic analysis should succeed");

    statements
}

#[test]
fn stopping_ready_session_prevents_execution() {
    let statements = prepare("set(score, 10)\n");
    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.status(), RuntimeSessionStatus::Ready);
    assert_eq!(session.steps_executed(), 0);

    assert_eq!(session.stop(), RuntimeSessionStatus::Stopped);
    assert!(session.is_finished());

    assert_eq!(session.step(), RuntimeSessionStatus::Stopped);
    assert_eq!(session.steps_executed(), 0);
    assert!(!session.has_variable("score"));
}

#[test]
fn stopping_paused_session_preserves_execution_state() {
    let statements = prepare(
        "set(score, 10)\n\
         set(score, 20)\n\
         show(score)\n",
    );

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(
        format!("{:?}", session.get_variable("score")),
        "Some(Number(10))"
    );

    let steps_before_stop = session.steps_executed();
    let actions_before_stop = session.actions().len();
    let snapshots_before_stop = session.snapshots().len();
    let frames_before_stop = session.frame_count();

    assert_eq!(session.stop(), RuntimeSessionStatus::Stopped);

    assert_eq!(
        format!("{:?}", session.get_variable("score")),
        "Some(Number(10))"
    );
    assert_eq!(session.steps_executed(), steps_before_stop);
    assert_eq!(session.actions().len(), actions_before_stop);
    assert_eq!(session.snapshots().len(), snapshots_before_stop);
    assert_eq!(session.frame_count(), frames_before_stop);
}

#[test]
fn stopped_session_cannot_resume_or_execute_more_statements() {
    let statements = prepare(
        "set(first, 1)\n\
         set(second, 2)\n",
    );

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.stop(), RuntimeSessionStatus::Stopped);

    let steps_at_stop = session.steps_executed();
    let actions_at_stop = session.actions().len();
    let snapshots_at_stop = session.snapshots().len();

    assert_eq!(session.step(), RuntimeSessionStatus::Stopped);
    assert_eq!(session.stop(), RuntimeSessionStatus::Stopped);

    assert_eq!(session.steps_executed(), steps_at_stop);
    assert_eq!(session.actions().len(), actions_at_stop);
    assert_eq!(session.snapshots().len(), snapshots_at_stop);
    assert!(!session.has_variable("second"));
}

#[test]
fn stopping_completed_session_does_not_change_its_status() {
    let statements = prepare("set(score, 10)\n");
    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Completed);

    assert_eq!(session.stop(), RuntimeSessionStatus::Completed);
    assert_eq!(session.status(), RuntimeSessionStatus::Completed);
    assert_eq!(
        format!("{:?}", session.get_variable("score")),
        "Some(Number(10))"
    );
}

#[test]
fn stopping_failed_session_does_not_replace_its_error() {
    let statements = prepare(
        "set(score, 100)\n\
         set(result, score / 0)\n",
    );

    let mut session = RuntimeSession::new(&statements);

    assert_eq!(session.step(), RuntimeSessionStatus::Paused);
    assert_eq!(session.step(), RuntimeSessionStatus::Failed);

    let original_error = format!("{:?}", session.error());

    assert_eq!(session.stop(), RuntimeSessionStatus::Failed);
    assert_eq!(session.status(), RuntimeSessionStatus::Failed);
    assert_eq!(format!("{:?}", session.error()), original_error);
}
