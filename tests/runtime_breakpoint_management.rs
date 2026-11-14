use rcompiler::breakpoint::{BreakpointId, BreakpointInfo};
use rcompiler::evaluator::Value;
use rcompiler::event_category::ExecutionEventCategory;
use rcompiler::{Breakpoint, BreakpointSet, compile, evaluate_with_trace};

fn create_trace(source: &str) -> rcompiler::ExecutionTrace {
    let statements = compile(source).expect("Program should compile");
    evaluate_with_trace(&statements).expect("Program should execute successfully")
}

fn source_line_breakpoint(line: usize) -> Breakpoint {
    Breakpoint::SourceLine { line }
}

#[test]
fn managed_breakpoints_receive_stable_unique_ids() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));
    let second = breakpoints.add_managed(source_line_breakpoint(2));

    assert_ne!(first, second);
    assert_eq!(first, BreakpointId(1));
    assert_eq!(second, BreakpointId(2));
}

#[test]
fn adding_duplicate_breakpoint_returns_existing_id() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));
    let duplicate = breakpoints.add_managed(source_line_breakpoint(1));

    assert_eq!(first, duplicate);
    assert_eq!(breakpoints.len(), 1);
}

#[test]
fn removing_breakpoint_by_id_preserves_other_ids() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));
    let second = breakpoints.add_managed(source_line_breakpoint(2));
    let third = breakpoints.add_managed(source_line_breakpoint(3));

    assert!(breakpoints.remove_by_id(second));
    assert_eq!(breakpoints.len(), 2);

    assert!(breakpoints.get(first).is_some());
    assert!(breakpoints.get(second).is_none());
    assert!(breakpoints.get(third).is_some());
}

#[test]
fn removing_breakpoint_by_rule_preserves_other_ids() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));
    let second = breakpoints.add_managed(source_line_breakpoint(2));

    assert!(breakpoints.remove(&source_line_breakpoint(1)));

    assert!(breakpoints.get(first).is_none());
    assert!(breakpoints.get(second).is_some());
}

#[test]
fn removed_breakpoint_ids_are_not_reused() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));

    assert!(breakpoints.remove_by_id(first));

    let second = breakpoints.add_managed(source_line_breakpoint(2));

    assert_ne!(first, second);
}

#[test]
fn clearing_breakpoints_does_not_reset_id_counter() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));

    breakpoints.clear();

    assert!(breakpoints.is_empty());

    let second = breakpoints.add_managed(source_line_breakpoint(2));

    assert_ne!(first, second);
}

#[test]
fn disabling_and_enabling_breakpoints_works() {
    let mut breakpoints = BreakpointSet::new();

    let id = breakpoints.add_managed(source_line_breakpoint(1));

    assert_eq!(breakpoints.is_enabled(id), Some(true));

    assert!(breakpoints.disable(id));
    assert_eq!(breakpoints.is_enabled(id), Some(false));

    assert!(breakpoints.enable(id));
    assert_eq!(breakpoints.is_enabled(id), Some(true));
}

#[test]
fn unknown_ids_cannot_be_enabled_or_removed() {
    let mut breakpoints = BreakpointSet::new();

    let unknown = BreakpointId(999);

    assert!(!breakpoints.enable(unknown));
    assert!(!breakpoints.disable(unknown));
    assert!(!breakpoints.remove_by_id(unknown));
    assert_eq!(breakpoints.is_enabled(unknown), None);
    assert!(breakpoints.get(unknown).is_none());
}

#[test]
fn breakpoint_inspection_returns_configuration_and_enabled_status() {
    let mut breakpoints = BreakpointSet::new();

    let first_rule = source_line_breakpoint(1);
    let second_rule = Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    };

    let first = breakpoints.add_managed(first_rule.clone());
    let second = breakpoints.add_managed(second_rule.clone());

    breakpoints.disable(second);

    let first_info = breakpoints
        .get(first)
        .expect("First breakpoint should exist");
    let second_info = breakpoints
        .get(second)
        .expect("Second breakpoint should exist");

    assert_eq!(
        first_info,
        BreakpointInfo {
            id: first,
            breakpoint: first_rule,
            enabled: true,
        }
    );

    assert_eq!(
        second_info,
        BreakpointInfo {
            id: second,
            breakpoint: second_rule,
            enabled: false,
        }
    );
}

#[test]
fn entries_preserve_registration_order_and_enabled_status() {
    let mut breakpoints = BreakpointSet::new();

    let first = breakpoints.add_managed(source_line_breakpoint(1));
    let second = breakpoints.add_managed(source_line_breakpoint(2));
    let third = breakpoints.add_managed(source_line_breakpoint(3));

    breakpoints.disable(second);

    let entries = breakpoints.entries();

    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].id, first);
    assert_eq!(entries[1].id, second);
    assert_eq!(entries[2].id, third);

    assert!(entries[0].enabled);
    assert!(!entries[1].enabled);
    assert!(entries[2].enabled);
}

#[test]
fn disabled_event_breakpoints_are_excluded_from_matching() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    let enabled = breakpoints.add_managed(source_line_breakpoint(1));
    let disabled = breakpoints.add_managed(Breakpoint::Category {
        category: ExecutionEventCategory::Variable,
    });

    assert!(breakpoints.disable(disabled));

    let positions = breakpoints.matching_positions(&trace);

    assert!(!positions.is_empty());

    let hits: Vec<_> = breakpoints.matching_hits(&trace);

    assert!(hits.iter().all(|hit| hit.breakpoint_id == enabled));
}

#[test]
fn disabled_conditional_breakpoints_are_excluded_from_matching() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    let id = breakpoints.add_managed(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: rcompiler::breakpoint::ValueComparison::Equal,
        value: Value::Number(10),
    });

    assert!(!breakpoints.matching_positions(&trace).is_empty());

    assert!(breakpoints.disable(id));

    assert!(breakpoints.matching_positions(&trace).is_empty());
    assert!(breakpoints.matching_hits(&trace).is_empty());
}

#[test]
fn disabled_breakpoints_are_excluded_from_hits_at_position() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    let id = breakpoints.add_managed(source_line_breakpoint(1));

    let position = breakpoints
        .matching_positions(&trace)
        .into_iter()
        .next()
        .expect("Enabled breakpoint should match");

    assert_eq!(breakpoints.hits_at(&trace, position).len(), 1);

    assert!(breakpoints.disable(id));

    assert!(breakpoints.hits_at(&trace, position).is_empty());
}
