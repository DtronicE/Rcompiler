use rcompiler::breakpoint::{
    BreakpointGroupInfo, BreakpointId, BreakpointInfo, DEFAULT_BREAKPOINT_GROUP, ValueComparison,
};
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
            group: DEFAULT_BREAKPOINT_GROUP.to_string(),
            group_enabled: true,
        }
    );

    assert_eq!(
        second_info,
        BreakpointInfo {
            id: second,
            breakpoint: second_rule,
            enabled: false,
            group: DEFAULT_BREAKPOINT_GROUP.to_string(),
            group_enabled: true,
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

    let hits = breakpoints.matching_hits(&trace);

    assert!(hits.iter().all(|hit| hit.breakpoint_id == enabled));
}

#[test]
fn disabled_conditional_breakpoints_are_excluded_from_matching() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    let id = breakpoints.add_managed(Breakpoint::VariableValue {
        name: "score".to_string(),
        comparison: ValueComparison::Equal,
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

// -----------------------------------------------------------------------------
// Breakpoint group tests
// -----------------------------------------------------------------------------

#[test]
fn default_group_is_created_automatically() {
    let breakpoints = BreakpointSet::new();

    assert!(breakpoints.has_group(DEFAULT_BREAKPOINT_GROUP));
    assert_eq!(
        breakpoints.is_group_enabled(DEFAULT_BREAKPOINT_GROUP),
        Some(true)
    );

    assert_eq!(
        breakpoints.groups(),
        vec![BreakpointGroupInfo {
            name: DEFAULT_BREAKPOINT_GROUP.to_string(),
            enabled: true,
            breakpoint_count: 0,
        }]
    );
}

#[test]
fn named_groups_can_be_created() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));
    assert!(breakpoints.create_group("Functions"));

    assert!(breakpoints.has_group("Loops"));
    assert!(breakpoints.has_group("Functions"));
}

#[test]
fn empty_and_duplicate_group_names_are_rejected() {
    let mut breakpoints = BreakpointSet::new();

    assert!(!breakpoints.create_group(""));
    assert!(!breakpoints.create_group("   "));
    assert!(!breakpoints.create_group(DEFAULT_BREAKPOINT_GROUP));

    assert!(breakpoints.create_group("Loops"));
    assert!(!breakpoints.create_group("Loops"));
}

#[test]
fn group_names_are_trimmed() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("  Loops  "));
    assert!(breakpoints.has_group("Loops"));

    let id = breakpoints
        .add_managed_to_group(" Loops ", source_line_breakpoint(1))
        .expect("Trimmed group name should be accepted");

    assert_eq!(
        breakpoints.get(id).expect("Breakpoint should exist").group,
        "Loops"
    );
}

#[test]
fn breakpoints_can_be_added_to_named_groups() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let id = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(5))
        .expect("Breakpoint should be added");

    let info = breakpoints.get(id).expect("Breakpoint should exist");

    assert_eq!(info.group, "Loops");
    assert!(info.enabled);
    assert!(info.group_enabled);
}

#[test]
fn adding_to_unknown_group_is_rejected() {
    let mut breakpoints = BreakpointSet::new();

    assert!(
        breakpoints
            .add_managed_to_group("Unknown", source_line_breakpoint(1))
            .is_none()
    );

    assert!(breakpoints.is_empty());
}

#[test]
fn identical_breakpoints_are_not_duplicated_across_groups() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let id = breakpoints.add_managed(source_line_breakpoint(1));

    assert!(
        breakpoints
            .add_managed_to_group("Loops", source_line_breakpoint(1))
            .is_none()
    );

    assert_eq!(breakpoints.len(), 1);
    assert_eq!(breakpoints.get(id).unwrap().group, DEFAULT_BREAKPOINT_GROUP);
}

#[test]
fn identical_breakpoints_in_the_same_group_return_existing_id() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let first = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(1))
        .unwrap();

    let duplicate = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(1))
        .unwrap();

    assert_eq!(first, duplicate);
    assert_eq!(breakpoints.len(), 1);
}

#[test]
fn group_inspection_reports_breakpoint_counts() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));
    assert!(breakpoints.create_group("Functions"));

    breakpoints.add_managed(source_line_breakpoint(1));
    breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(2))
        .unwrap();
    breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(3))
        .unwrap();

    assert_eq!(
        breakpoints.groups(),
        vec![
            BreakpointGroupInfo {
                name: DEFAULT_BREAKPOINT_GROUP.to_string(),
                enabled: true,
                breakpoint_count: 1,
            },
            BreakpointGroupInfo {
                name: "Loops".to_string(),
                enabled: true,
                breakpoint_count: 2,
            },
            BreakpointGroupInfo {
                name: "Functions".to_string(),
                enabled: true,
                breakpoint_count: 0,
            },
        ]
    );
}

#[test]
fn group_entries_return_only_breakpoints_in_that_group() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    breakpoints.add_managed(source_line_breakpoint(1));

    let loop_id = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(2))
        .unwrap();

    let entries = breakpoints.entries_in_group("Loops");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, loop_id);
    assert_eq!(entries[0].group, "Loops");
}

#[test]
fn disabling_group_excludes_all_its_breakpoints_from_matching() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    assert!(
        !breakpoints
            .matching_positions_in_group(&trace, "Variables")
            .is_empty()
    );

    assert!(breakpoints.disable_group("Variables"));

    assert!(
        breakpoints
            .matching_positions_in_group(&trace, "Variables")
            .is_empty()
    );
    assert!(
        breakpoints
            .matching_hits_in_group(&trace, "Variables")
            .is_empty()
    );
}

#[test]
fn enabling_group_restores_matching_without_changing_individual_states() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    let id = breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    assert!(breakpoints.disable_group("Variables"));
    assert_eq!(breakpoints.is_enabled(id), Some(true));
    assert_eq!(breakpoints.is_effectively_enabled(id), Some(false));

    assert!(breakpoints.enable_group("Variables"));

    assert_eq!(breakpoints.is_enabled(id), Some(true));
    assert_eq!(breakpoints.is_effectively_enabled(id), Some(true));
    assert!(
        !breakpoints
            .matching_positions_in_group(&trace, "Variables")
            .is_empty()
    );
}

#[test]
fn individual_disabled_state_is_preserved_when_group_is_reenabled() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let id = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(1))
        .unwrap();

    assert!(breakpoints.disable(id));
    assert!(breakpoints.disable_group("Loops"));
    assert!(breakpoints.enable_group("Loops"));

    assert_eq!(breakpoints.is_enabled(id), Some(false));
    assert_eq!(breakpoints.is_effectively_enabled(id), Some(false));
}

#[test]
fn unknown_groups_cannot_be_enabled_or_disabled() {
    let mut breakpoints = BreakpointSet::new();

    assert!(!breakpoints.enable_group("Unknown"));
    assert!(!breakpoints.disable_group("Unknown"));
    assert_eq!(breakpoints.is_group_enabled("Unknown"), None);
}

#[test]
fn group_filtering_returns_only_matching_group_hits() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    let default_id = breakpoints.add_managed(source_line_breakpoint(1));

    let group_id = breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    let all_hits = breakpoints.matching_hits(&trace);
    let group_hits = breakpoints.matching_hits_in_group(&trace, "Variables");

    assert!(!all_hits.is_empty());
    assert!(!group_hits.is_empty());

    assert!(group_hits.iter().all(|hit| hit.breakpoint_id == group_id));
    assert!(group_hits.iter().all(|hit| hit.group == "Variables"));
    assert!(all_hits.iter().any(|hit| hit.breakpoint_id == default_id));
}

#[test]
fn group_position_filtering_preserves_original_timeline_positions() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    let group_positions = breakpoints.matching_positions_in_group(&trace, "Variables");
    let group_hits = breakpoints.matching_hits_in_group(&trace, "Variables");

    assert!(!group_positions.is_empty());

    for position in group_positions {
        assert!(group_hits.iter().any(|hit| hit.position == position));
    }
}

#[test]
fn group_filtered_hits_at_position_exclude_other_groups() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    breakpoints.add_managed(source_line_breakpoint(1));

    let group_id = breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    let position = breakpoints
        .matching_positions_in_group(&trace, "Variables")
        .into_iter()
        .next()
        .expect("Group breakpoint should match");

    let hits = breakpoints.hits_at_in_group(&trace, position, "Variables");

    assert!(!hits.is_empty());
    assert!(hits.iter().all(|hit| hit.breakpoint_id == group_id));
}

#[test]
fn group_filtered_next_position_search_works() {
    let trace = create_trace("set(score, 10)");

    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Variables"));

    breakpoints
        .add_managed_to_group(
            "Variables",
            Breakpoint::Category {
                category: ExecutionEventCategory::Variable,
            },
        )
        .unwrap();

    let first = breakpoints
        .next_position_after_in_group(&trace, None, "Variables")
        .expect("Group should have a matching position");

    assert!(
        breakpoints
            .next_position_after_in_group(&trace, Some(first), "Variables")
            .is_none_or(|next| next > first)
    );
}

#[test]
fn removing_breakpoint_updates_group_count() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let id = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(1))
        .unwrap();

    assert_eq!(breakpoints.groups()[1].breakpoint_count, 1);

    assert!(breakpoints.remove_by_id(id));

    assert_eq!(breakpoints.groups()[1].breakpoint_count, 0);
}

#[test]
fn clearing_breakpoints_preserves_groups() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    breakpoints.add_managed(source_line_breakpoint(1));
    breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(2))
        .unwrap();

    breakpoints.clear();

    assert!(breakpoints.is_empty());
    assert!(breakpoints.has_group("Loops"));
    assert_eq!(breakpoints.groups()[1].breakpoint_count, 0);
}

#[test]
fn group_disabled_state_is_included_in_breakpoint_inspection() {
    let mut breakpoints = BreakpointSet::new();

    assert!(breakpoints.create_group("Loops"));

    let id = breakpoints
        .add_managed_to_group("Loops", source_line_breakpoint(1))
        .unwrap();

    assert!(breakpoints.disable_group("Loops"));

    let info = breakpoints.get(id).expect("Breakpoint should exist");

    assert!(info.enabled);
    assert!(!info.group_enabled);
    assert_eq!(info.group, "Loops");
    assert_eq!(breakpoints.is_effectively_enabled(id), Some(false));
}
