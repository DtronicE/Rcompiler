use rcompiler::{
    Breakpoint, BreakpointSet, ExecutionEventCategory, PlaybackStatus, TracePlayback, compile,
    evaluate_with_trace,
};

fn create_trace(source: &str) -> rcompiler::ExecutionTrace {
    let statements = compile(source).expect("Program should compile");

    evaluate_with_trace(&statements).expect("Program should execute")
}

#[test]
fn source_line_breakpoint_matches_events_on_requested_line() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLine { line: 2 });

    let positions = breakpoints.matching_positions(&trace);

    assert_eq!(positions.len(), 1);

    let event = trace
        .event_at(positions[0])
        .expect("Matching position should contain an event");

    assert_eq!(event.location.as_ref().unwrap().line, 2);
}

#[test]
fn exact_source_location_breakpoint_matches_line_and_column() {
    let trace = create_trace(
        "set(score, 10)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLocation { line: 2, column: 1 });

    let positions = breakpoints.matching_positions(&trace);

    assert_eq!(positions.len(), 1);

    let event = trace
        .event_at(positions[0])
        .expect("Matching position should contain an event");

    assert_eq!(
        event.location,
        Some(rcompiler::diagnostics::SourceLocation { line: 2, column: 1 })
    );
}

#[test]
fn category_breakpoint_matches_all_events_in_category() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let positions = breakpoints.matching_positions(&trace);

    assert_eq!(positions.len(), 2);

    for position in positions {
        let event = trace
            .event_at(position)
            .expect("Matching position should contain an event");

        assert_eq!(event.category(), ExecutionEventCategory::Variable);
    }
}

#[test]
fn repeated_loop_events_match_the_same_source_breakpoint() {
    let trace = create_trace(
        "set(score, 0)\n\
         repeat(2)\n\
             set(score, score + 1)\n\
         end\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLine { line: 3 });

    let positions = breakpoints.matching_positions(&trace);

    assert_eq!(positions.len(), 2);

    for position in &positions {
        let event = trace
            .event_at(*position)
            .expect("Matching position should contain an event");

        assert_eq!(event.location.as_ref().unwrap().line, 3);
    }

    assert!(positions[0] < positions[1]);
}

#[test]
fn empty_breakpoint_set_matches_nothing() {
    let trace = create_trace("set(score, 10)\nshow(score)");

    let breakpoints = BreakpointSet::new();

    assert!(breakpoints.is_empty());
    assert_eq!(breakpoints.matching_positions(&trace), Vec::<usize>::new());
    assert_eq!(breakpoints.next_position_after(&trace, None), None);
}

#[test]
fn breakpoint_set_does_not_add_duplicate_rules() {
    let mut breakpoints = BreakpointSet::new();

    let breakpoint = Breakpoint::SourceLine { line: 5 };

    breakpoints.add(breakpoint.clone());
    breakpoints.add(breakpoint);

    assert_eq!(breakpoints.len(), 1);
}

#[test]
fn breakpoint_can_be_removed_and_cleared() {
    let mut breakpoints = BreakpointSet::new();

    let first = Breakpoint::SourceLine { line: 3 };
    let second = Breakpoint::Category {
        category: ExecutionEventCategory::Output,
    };

    breakpoints.add(first.clone());
    breakpoints.add(second.clone());

    assert_eq!(breakpoints.len(), 2);
    assert!(breakpoints.remove(&first));
    assert!(!breakpoints.remove(&first));

    assert_eq!(breakpoints.len(), 1);

    breakpoints.clear();

    assert!(breakpoints.is_empty());
}

#[test]
fn next_position_after_skips_current_matching_position() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let positions = breakpoints.matching_positions(&trace);

    assert_eq!(positions.len(), 2);

    assert_eq!(
        breakpoints.next_position_after(&trace, None),
        Some(positions[0])
    );

    assert_eq!(
        breakpoints.next_position_after(&trace, Some(positions[0])),
        Some(positions[1])
    );

    assert_eq!(
        breakpoints.next_position_after(&trace, Some(positions[1])),
        None
    );
}

#[test]
fn breakpoint_matching_does_not_modify_execution_trace() {
    let trace = create_trace("set(score, 10)\nshow(score)");

    let original_event_count = trace.events.len();
    let original_snapshot_count = trace.snapshots.len();
    let original_timeline_count = trace.timeline.len();

    let mut breakpoints = BreakpointSet::new();

    breakpoints.add(Breakpoint::SourceLine { line: 1 });
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Output,
    });

    let _ = breakpoints.matching_positions(&trace);

    assert_eq!(trace.events.len(), original_event_count);
    assert_eq!(trace.snapshots.len(), original_snapshot_count);
    assert_eq!(trace.timeline.len(), original_timeline_count);
}

#[test]
fn playback_continues_to_first_matching_breakpoint() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let expected = breakpoints.matching_positions(&trace)[0];

    let mut playback = TracePlayback::new();

    let position = playback.continue_to_breakpoint(&trace, &breakpoints);

    assert_eq!(position, Some(expected));
    assert_eq!(playback.position(), Some(expected));
    assert_eq!(playback.status(), PlaybackStatus::Paused);
}

#[test]
fn playback_continues_to_next_breakpoint_without_repeating_current_one() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let expected = breakpoints.matching_positions(&trace);

    assert_eq!(expected.len(), 2);

    let mut playback = TracePlayback::new();

    assert_eq!(
        playback.continue_to_breakpoint(&trace, &breakpoints),
        Some(expected[0])
    );

    assert_eq!(
        playback.continue_to_breakpoint(&trace, &breakpoints),
        Some(expected[1])
    );

    assert_eq!(playback.position(), Some(expected[1]));
    assert_eq!(playback.status(), PlaybackStatus::Paused);
}

#[test]
fn playback_preserves_position_when_no_later_breakpoint_exists() {
    let trace = create_trace("set(score, 10)\nshow(score)");

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::SourceLine { line: 1 });

    let mut playback = TracePlayback::new();

    let first_position = playback
        .continue_to_breakpoint(&trace, &breakpoints)
        .expect("First breakpoint should be found");

    assert_eq!(playback.continue_to_breakpoint(&trace, &breakpoints), None);

    assert_eq!(playback.position(), Some(first_position));
    assert_eq!(playback.status(), PlaybackStatus::Paused);
}

#[test]
fn playback_handles_empty_trace_and_breakpoint_set() {
    let trace = rcompiler::ExecutionTrace::default();
    let breakpoints = BreakpointSet::new();

    let mut playback = TracePlayback::new();

    assert_eq!(playback.continue_to_breakpoint(&trace, &breakpoints), None);

    assert_eq!(playback.position(), None);
    assert_eq!(playback.status(), PlaybackStatus::Paused);
}

#[test]
fn playback_can_continue_to_breakpoint_after_manual_navigation() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Output,
    });

    let mut playback = TracePlayback::new();

    assert_eq!(playback.step_forward(&trace), Some(0));

    let expected = breakpoints.matching_positions(&trace)[0];

    assert_eq!(
        playback.continue_to_breakpoint(&trace, &breakpoints),
        Some(expected)
    );
}

#[test]
fn playback_breakpoint_navigation_preserves_trace_contents() {
    let trace = create_trace(
        "set(score, 10)\n\
         set(score, score + 1)\n\
         show(score)",
    );

    let original_event_count = trace.events.len();
    let original_snapshot_count = trace.snapshots.len();
    let original_timeline_count = trace.timeline.len();

    let mut breakpoints = BreakpointSet::new();
    breakpoints.add(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    let mut playback = TracePlayback::new();

    let _ = playback.continue_to_breakpoint(&trace, &breakpoints);

    assert_eq!(trace.events.len(), original_event_count);
    assert_eq!(trace.snapshots.len(), original_snapshot_count);
    assert_eq!(trace.timeline.len(), original_timeline_count);
}
