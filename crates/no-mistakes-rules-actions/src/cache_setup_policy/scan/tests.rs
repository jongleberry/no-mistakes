use super::*;
use crate::cache_setup_policy::options::{compile, CacheKeyShape, Options, SetupDeadline};

fn sample_options() -> Compiled {
    compile(Options {
        caches: vec![CacheKeyShape {
            uses: "actions/cache".into(),
            path: ".cache/widgets".into(),
            key_pattern: r"widgets-\$\{\{ hashFiles\('.*'\) \}\}".into(),
        }],
        setup: vec![SetupDeadline {
            uses: "actions/setup-node".into(),
            max_minutes: 3,
        }],
        ..Options::default()
    })
    .unwrap()
}

fn parse_yaml(source: &str) -> serde_yaml::Value {
    serde_yaml::from_str(source).unwrap()
}

#[test]
fn target_kind_respects_workflows_composite_and_cache_only_skip() {
    let both = sample_options();
    assert_eq!(target_kind(".github/workflows/ci.yml", &both), Some(false));
    assert_eq!(target_kind(".github/workflows/sub/ci.yml", &both), None);
    assert_eq!(
        target_kind(".github/actions/foo/action.yml", &both),
        Some(true)
    );
    assert_eq!(
        target_kind("tools/actions/example/action.yaml", &both),
        Some(true)
    );
    assert_eq!(target_kind("README.md", &both), None);

    let setup_only = compile(Options {
        setup: vec![SetupDeadline {
            uses: "actions/setup-node".into(),
            max_minutes: 3,
        }],
        ..Options::default()
    })
    .unwrap();
    assert_eq!(
        target_kind(".github/actions/foo/action.yml", &setup_only),
        None
    );
    assert_eq!(
        target_kind(".github/workflows/ci.yml", &setup_only),
        Some(false)
    );
}

#[test]
fn checks_workflow_steps_parallel_deadlines_and_cache_paths() {
    let src = "\
jobs:
  build:
    steps:
      - run: echo ok
      - parallel:
          - uses: actions/setup-node@v4
            timeout-minutes: 5
          - uses: actions/cache@v4
            with:
              path: |
                ./.cache/widgets/
                ${{ env.EXTRA }}
              key: ${{ env.OPAQUE }}
      - uses: actions/cache@v4
        with:
          path:
            - .cache/widgets
            - 123
          key: bad-key
      - uses: actions/cache@v4
        with:
          path: .cache/widgets
          key: widgets-${{ hashFiles('**/lock.json') }}
      - uses: actions/cache@v4
        with:
          path: .cache/widgets
          key: ${{ matrix.a
      - uses: actions/setup-node@v4
        timeout-minutes: 3
      - uses: actions/setup-node@v4
        timeout-minutes: ${{ vars.CAP }}
";
    let findings = check_parsed(
        ".github/workflows/ci.yml",
        src,
        &parse_yaml(src),
        false,
        &sample_options(),
    );
    let mut targets: Vec<_> = findings
        .iter()
        .map(|row| (row.line, row.target.as_deref()))
        .collect();
    targets.sort();
    assert_eq!(
        targets,
        vec![
            (7, Some("setup-deadline")),
            (10, Some("unanalyzable")),
            (13, Some("unanalyzable")),
            (16, Some("unanalyzable")),
            (19, Some("cache-key-shape")),
            (27, Some("unanalyzable")),
            (31, Some("unanalyzable")),
        ]
    );
}

#[test]
fn checks_malformed_structures_and_composite_actions() {
    let options = sample_options();
    let bad_jobs = "name: nope\n";
    assert_eq!(
        check_parsed(
            ".github/workflows/ci.yml",
            bad_jobs,
            &parse_yaml(bad_jobs),
            false,
            &options
        )[0]
        .target
        .as_deref(),
        Some("unanalyzable")
    );

    let bad_job_and_steps = "\
jobs:
  scalar: nope
  bad_steps:
    steps: nope
  list:
    steps:
      - nope
      - uses: ${{ inputs.action }}
      - uses: actions/cache@v4
        with: bad
";
    let rows = check_parsed(
        ".github/workflows/ci.yml",
        bad_job_and_steps,
        &parse_yaml(bad_job_and_steps),
        false,
        &options,
    );
    assert_eq!(rows.len(), 5);
    assert!(rows
        .iter()
        .all(|row| row.target.as_deref() == Some("unanalyzable")));

    let node_action = "runs:\n  using: node20\n  main: dist/index.js\n";
    assert!(check_parsed(
        ".github/actions/a/action.yml",
        node_action,
        &parse_yaml(node_action),
        true,
        &options,
    )
    .is_empty());

    let missing_steps = "runs:\n  using: composite\n";
    let rows = check_parsed(
        ".github/actions/a/action.yml",
        missing_steps,
        &parse_yaml(missing_steps),
        true,
        &options,
    );
    assert_eq!(rows.len(), 1);
    assert!(rows[0]
        .message
        .contains("composite action needs a steps sequence"));

    let bad_using = "runs:\n  using: ${{ matrix.runtime }}\n";
    let rows = check_parsed(
        ".github/actions/a/action.yml",
        bad_using,
        &parse_yaml(bad_using),
        true,
        &options,
    );
    assert_eq!(rows.len(), 1);
    assert!(rows[0].message.contains("runs.using literally"));
}
