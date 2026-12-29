use super::{command_list_size, command_list_size_exceeds, commands_for_plan};
use crate::tests::{Confidence, GroupedExecutionTarget, SelectedTest, TestPlan};
use no_mistakes::codebase::test_discovery::TestExecutionTarget;

fn plan(width: usize, rows: usize) -> TestPlan {
    TestPlan {
        selected_tests: (0..rows)
            .map(|row| SelectedTest {
                test_file: format!("test-{row}.test.ts"),
                kind: None,
                native_scope: Default::default(),
                confidence: Confidence::High,
                reasons: vec![],
                targets: vec![TestExecutionTarget {
                    runner: "vitest".to_string(),
                    cwd: None,
                    config: None,
                    workspace: false,
                    project: None,
                    base_command: vec!["pnpm".to_string(), "vitest".to_string()],
                    runner_args: vec![format!("test-{row}-{}.test.ts", "x".repeat(width))],
                }],
            })
            .collect(),
        ..Default::default()
    }
}

fn rendered_size(plan: &TestPlan) -> usize {
    commands_for_plan(plan)
        .iter()
        .map(|command| command.encode_utf16().count() + 1)
        .sum()
}

#[test]
fn command_list_size_matches_the_rendered_command_output() {
    let mut plan = plan(8, 4);
    plan.selected_tests.push(plan.selected_tests[0].clone());
    for dir in ["app", "team's 📦"] {
        let mut mapped = plan.selected_tests[0].clone();
        mapped.targets[0].cwd = Some(dir.into());
        plan.selected_tests.push(mapped);
    }
    assert_eq!(commands_for_plan(&plan).len(), 6);
    let expected = rendered_size(&plan);
    assert_eq!(command_list_size(&plan), expected);
    assert!(!command_list_size_exceeds(&plan, expected));
    assert!(command_list_size_exceeds(&plan, expected - 1));
}

#[test]
fn command_list_size_stops_at_a_full_suite_cargo_command_over_the_limit() {
    let plan = TestPlan {
        execution_targets: vec![GroupedExecutionTarget {
            runner: "cargo".into(),
            base_command: vec!["cargo".into(), "test".into()],
            runner_args: vec!["--lib".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(command_list_size_exceeds(&plan, 1));
}

#[test]
fn command_list_size_does_not_materialize_the_command_output() {
    let plan = plan(2048, 64);
    let expected = rendered_size(&plan);
    assert!(expected > 100_000);
    let (size, bytes) =
        crate::test_support::allocations::observe_bytes(|| command_list_size(&plan));
    assert_eq!(size, expected);
    assert!(
        bytes < expected / 2,
        "allocated {bytes} bytes for {expected} UTF-16 units"
    );
}
