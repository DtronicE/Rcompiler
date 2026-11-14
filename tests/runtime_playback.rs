use rcompiler::evaluate_with_trace;
use rcompiler::lexer::tokenize;
use rcompiler::parser::Parser;
use rcompiler::playback::{PlaybackStatus, TracePlayback};
use rcompiler::semantic::analyze;
use rcompiler::trace::TimelineItem;

fn prepare(source: &str) -> rcompiler::ExecutionTrace {
    let tokens = tokenize(source).expect("Lexer should tokenize the program");
    let mut parser = Parser::new(&tokens);
    let statements = parser.parse().expect("Parser should parse the program");

    analyze(&statements).expect("Semantic analysis should succeed");

    evaluate_with_trace(&statements).expect("Program should execute")
}

#[test]
fn new_playback_starts_paused_without_a_position() {
    let playback = TracePlayback::new();

    assert_eq!(playback.status(), PlaybackStatus::Paused);
    assert_eq!(playback.position(), None);
    assert!(!playback.is_finished());
}

#[test]
fn play_starts_at_the_first_timeline_entry() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.play(&trace);

    assert_eq!(playback.status(), PlaybackStatus::Playing);
    assert_eq!(playback.position(), Some(0));
}

#[test]
fn pause_preserves_the_current_position() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.play(&trace);
    playback.pause();

    assert_eq!(playback.status(), PlaybackStatus::Paused);
    assert_eq!(playback.position(), Some(0));
}

#[test]
fn step_forward_advances_one_timeline_entry() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    assert_eq!(playback.step_forward(&trace), Some(0));
    assert_eq!(playback.step_forward(&trace), Some(1));

    assert_eq!(playback.position(), Some(1));
    assert_eq!(playback.status(), PlaybackStatus::Finished);
}

#[test]
fn step_backward_moves_to_the_previous_entry() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.step_forward(&trace);
    playback.step_forward(&trace);

    assert_eq!(playback.step_backward(&trace), Some(0));
    assert_eq!(playback.position(), Some(0));
    assert_eq!(playback.status(), PlaybackStatus::Paused);
}

#[test]
fn playback_finishes_at_the_last_entry() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.play(&trace);

    while playback.step_forward(&trace).is_some() {}

    assert!(playback.is_finished());
    assert_eq!(playback.status(), PlaybackStatus::Finished);
    assert_eq!(playback.position(), Some(trace.timeline_len() - 1));
}

#[test]
fn restart_resets_position_and_status() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.play(&trace);
    playback.step_forward(&trace);
    playback.restart();

    assert_eq!(playback.position(), None);
    assert_eq!(playback.status(), PlaybackStatus::Paused);
    assert!(!playback.is_finished());
}

#[test]
fn current_item_returns_the_selected_timeline_item() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.step_forward(&trace);

    assert!(matches!(
        playback.current_item(&trace),
        Some(TimelineItem::Event(_))
    ));

    playback.step_forward(&trace);

    assert!(matches!(
        playback.current_item(&trace),
        Some(TimelineItem::Snapshot(_))
    ));
}

#[test]
fn current_state_returns_state_only_at_snapshot_positions() {
    let trace = prepare("set(score, 10)");
    let mut playback = TracePlayback::new();

    playback.step_forward(&trace);

    assert!(playback.current_state(&trace).is_none());

    playback.step_forward(&trace);

    let snapshot = playback
        .current_state(&trace)
        .expect("Current snapshot should expose runtime state");

    assert_eq!(
        snapshot.get_variable("score"),
        Some(&rcompiler::evaluator::Value::Number(10))
    );
}

#[test]
fn empty_trace_finishes_without_a_position() {
    let trace = prepare("");
    let mut playback = TracePlayback::new();

    playback.play(&trace);

    assert_eq!(playback.status(), PlaybackStatus::Finished);
    assert_eq!(playback.position(), None);
    assert!(playback.is_finished());
    assert!(playback.current_item(&trace).is_none());
    assert!(playback.current_state(&trace).is_none());
}

#[test]
fn playback_does_not_modify_the_execution_trace() {
    let trace = prepare("set(score, 10)");

    let original_event_count = trace.len();
    let original_snapshot_count = trace.snapshot_count();
    let original_timeline_count = trace.timeline_len();

    let mut playback = TracePlayback::new();

    playback.play(&trace);
    playback.step_forward(&trace);
    playback.step_backward(&trace);
    playback.restart();

    assert_eq!(trace.len(), original_event_count);
    assert_eq!(trace.snapshot_count(), original_snapshot_count);
    assert_eq!(trace.timeline_len(), original_timeline_count);
}
