use super::{StepLocation, StepLocations};

#[test]
fn uses_fallbacks_for_absent_workflow_locations() {
    let empty = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/empty-workflow.yml"
    ));
    let malformed = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/malformed/.github/workflows/malformed.yml"
    ));
    let workflow = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/workflow-location-fallbacks.yml"
    ));

    for (source, job) in [
        (empty, "missing"),
        (workflow, "missing"),
        (workflow, "no_steps"),
    ] {
        let steps = StepLocations::new(source).job_steps(job, 2);
        assert_eq!(steps.len(), 2);
        assert!(steps
            .iter()
            .all(|step| step.line == 1 && step.node.is_none()));
    }

    let locations = StepLocations::new(workflow);
    let invalid_steps = locations.job_steps("invalid_steps", 1);
    assert_eq!(invalid_steps.len(), 1);
    assert_eq!(invalid_steps[0].line, 11);
    assert!(invalid_steps[0].node.is_none());

    let parent = StepLocation {
        line: 8,
        node: None,
    };
    let steps = StepLocations::new(malformed).parallel_steps(parent, 1);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].line, 8);
    assert!(steps[0].node.is_none());
}

#[test]
fn block_item_line_recovers_a_separate_dash_without_crossing_a_key() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/workflow-step-dashes.yml"
    ));
    let locations = StepLocations::new(source);
    assert_eq!(locations.block_item_line(8, 3), 5);
    assert_eq!(locations.block_item_line(9, 3), 9);
    let steps = locations.job_steps("build", 2);
    assert_eq!(
        steps.iter().map(|step| step.line).collect::<Vec<_>>(),
        [5, 10]
    );
}
