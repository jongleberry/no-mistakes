use super::*;

// Output cases moved to cli_gha_snapshot_step_timeouts.

#[test]
fn removed_workflow_file_reports_duplicates_without_false_stale_entries() {
    let options = r#"
allow:
  - step: ".github/workflows/deleted.yml#build#checkout"
    reason: "Former exception."
  - step: ".github/workflows/deleted.yml#build#checkout"
    reason: "Duplicate former exception."
"#;
    // `check` discovers ci.yml. An empty file list is not a CLI invocation.
    let findings = run_files("deleted-workflow", options, &[]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("duplicate"));
}

#[test]
fn missing_workflow_source_is_skipped() {
    assert!(run_files("pass", "{}", &[".github/workflows/missing.yml"]).is_empty());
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
    let locs = super::super::yaml::StepLocations::new(source);
    let steps = locs.job_steps("build", 2);
    assert_eq!(steps[0].line, 5);
    assert!(steps[0].node.is_some());
    assert_eq!(steps[1].line, 8);
    let nested = locs.parallel_steps(steps[1], 1);
    assert_eq!(nested[0].line, 10);

    // Fallback paths: invalid YAML, missing job/steps, non-sequence steps, missing parallel.
    assert_eq!(
        super::super::yaml::StepLocations::new("jobs: [")
            .job_steps("build", 1)[0]
            .line,
        1
    );
    assert_eq!(
        super::super::yaml::StepLocations::new("jobs:\n  build:\n    steps: plain\n")
            .job_steps("build", 1)[0]
            .line,
        3
    );
    assert_eq!(locs.job_steps("absent", 1)[0].line, 1);
    assert_eq!(locs.parallel_steps(steps[0], 1)[0].line, 5);
}
