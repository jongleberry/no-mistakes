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

#[test]
fn bare_dash_step_reports_dash_line_and_keeps_parallel_node() {
    let source = "\
jobs:
  build:
    steps:
      # no-mistakes-disable-next-line github-actions-step-timeouts
      -
        # nested comment
        run: echo one
      -
        parallel:
          -
            run: echo nested
";
    let locs = StepLocations::new(source);
    let steps = locs.job_steps("build", 2);
    assert_eq!(steps[0].line, 5);
    assert!(steps[0].node.is_some());
    assert_eq!(steps[1].line, 8);
    let nested = locs.parallel_steps(steps[1], 1);
    assert_eq!(nested[0].line, 10);

    // Fallback paths: invalid YAML, missing job/steps, non-sequence steps, missing parallel.
    assert_eq!(
        StepLocations::new("jobs: [").job_steps("build", 1)[0].line,
        1
    );
    assert_eq!(
        StepLocations::new("jobs:\n  build:\n    steps: plain\n").job_steps("build", 1)[0].line,
        3
    );
    assert_eq!(locs.job_steps("absent", 1)[0].line, 1);
    assert_eq!(locs.parallel_steps(steps[0], 1)[0].line, 5);
}
