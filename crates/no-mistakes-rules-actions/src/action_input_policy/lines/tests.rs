use super::{input_line, job_input_line};

#[test]
fn absent_jobs_and_unknown_job_lines_stay_inert() {
    assert_eq!(input_line("name: Widgets\n", "build", 0, "uses"), 1);
    assert_eq!(
        input_line(
            "jobs:\n  build:\n    runs-on: ubuntu-latest\n",
            "build",
            0,
            "uses"
        ),
        1
    );
    let aliases = "\
defs:
  j: &j
    uses: example/reuse@v1
    with:
      keep-days: 1
  s: &s
    - uses: example/publish@v1
  step: &step
    uses: example/publish@v1
jobs:
  aliased: *j
  flow_with:
    steps:
      - uses: example/publish@v1
        with: { keep-days: 1 }
      - *step
  aliased_steps:
    steps: *s
  direct:
    uses: example/reuse@v1
";
    assert_eq!(job_input_line("jobs: [", "direct", "k"), 1);
    assert_eq!(job_input_line(aliases, "aliased", "keep-days"), 11);
    assert_eq!(job_input_line(aliases, "direct", "keep-days"), 20);
    assert_eq!(input_line(aliases, "flow_with", 0, "keep-days"), 14);
    assert_eq!(input_line(aliases, "flow_with", 1, "keep-days"), 16);
    assert_eq!(input_line(aliases, "aliased_steps", 0, "keep-days"), 1);
    assert_eq!(
        input_line(
            "runs:\n  using: composite\n  steps:\n    - uses: a/b@v1\n      with:\n        k: 1\n",
            "(composite)",
            0,
            "k"
        ),
        6
    );
}

#[test]
fn reusable_input_lines_prefer_the_key_then_the_job() {
    let source = r#"
jobs:
  publish:

    uses: example/publish-widget@v1
  ship:
    runs-on: ubuntu-latest
"#;
    assert_eq!(job_input_line(source, "publish", "keep-days"), 5);
    assert_eq!(job_input_line(source, "ship", "keep-days"), 6);
    assert_eq!(job_input_line(source, "missing", "uses"), 1);
    assert_eq!(job_input_line("name: Widgets\n", "build", "keep-days"), 1);
}

#[test]
fn aliased_composite_runs_use_the_fallback_location() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-action-input-policy/fixture/aliased-composite.yml"
    ));
    assert_eq!(input_line(source, "(composite)", 0, "keep-days"), 1);
}

#[test]
fn falls_back_when_step_input_locations_are_missing() {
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
    for (source, job, step, line) in [
        (empty, "build", 0, 1),
        (malformed, "build", 0, 1),
        (workflow, "missing", 0, 1),
        (workflow, "build", 4, 1),
        (workflow, "build", 0, 8),
    ] {
        assert_eq!(input_line(source, job, step, "path"), line);
    }
}
