use super::*;

fn value<'a>(step: &'a Step, name: &str) -> Option<&'a str> {
    step.fields
        .iter()
        .chain(&step.inputs)
        .rev()
        .find(|field| field.name == name)
        .map(|field| field.value.as_str())
}

#[test]
fn first_key_line_uses_block_keys_and_step_fallback() {
    let source = "\
jobs:
  unit:
    steps:
      - uses: actions/cache@v4
        with:
          action-timeout-s: 1
";
    assert_eq!(
        first_input_key_line(source, "unit", 0, "action-timeout-s", &["uses"]),
        6
    );
    assert_eq!(first_key_line(source, "missing", 0, &["uses"]), 1);
    assert_eq!(first_key_line(source, "unit", 3, &["uses"]), 1);
    let flow = "\
jobs:
  unit:
    steps:
      - uses: actions/cache@v4
        with: { action-timeout-s: 1 }
";
    assert_eq!(
        first_input_key_line(flow, "unit", 0, "action-timeout-s", &["uses", "with"]),
        4
    );
    let composite = "\
runs:
  using: composite
  steps:
    - uses: actions/cache@v4
";
    assert_eq!(first_key_line(composite, "(composite)", 0, &["uses"]), 4);
}

#[test]
fn flow_steps_accept_numbers_bools_sequences_and_skip_null_or_maps() {
    let source = "\
jobs:
  build:
    steps:
      - { id: lock, uses: actions/cache, run: echo, with: { path: .cache/widgets, key: 7, restore-keys: [widgets-, orders-] } }
      - { uses: actions/cache, with: { path: true, key: [], restore-keys: { nested: 1 } } }
      - { uses: actions/cache, with: { key: [1, widgets], path: null } }
";
    let jobs = walk_steps(source, false);
    assert_eq!(jobs.len(), 1);
    let steps = &jobs[0].steps;
    assert_eq!(steps.len(), 3);
    assert_eq!(value(&steps[0], "id"), Some("lock"));
    assert_eq!(value(&steps[0], "uses"), Some("actions/cache"));
    assert_eq!(value(&steps[0], "run"), Some("echo"));
    assert_eq!(value(&steps[0], "path"), Some(".cache/widgets"));
    assert_eq!(value(&steps[0], "key"), Some("7"));
    assert_eq!(value(&steps[0], "restore-keys"), Some("widgets-\norders-"));

    assert_eq!(value(&steps[1], "path"), Some("true"));
    assert!(value(&steps[1], "key").is_none());
    assert!(value(&steps[1], "restore-keys").is_none());

    assert_eq!(value(&steps[2], "key"), Some("widgets"));
    assert!(value(&steps[2], "path").is_none());
}

#[test]
fn quoted_and_block_scalars_decode_via_yaml_parser() {
    let source = "\
jobs:
  build:
    steps:
      - run: \"echo\\nstill\\nwidgets\"
      - run: 'it''s fine'
      - run: |
          echo first
          echo second
";
    let jobs = walk_steps(source, false);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    let steps = &jobs[0].steps;
    assert_eq!(steps.len(), 3, "{steps:?}");
    assert_eq!(value(&steps[0], "run"), Some("echo\nstill\nwidgets"));
    assert_eq!(value(&steps[1], "run"), Some("it's fine"));
    assert_eq!(value(&steps[2], "run"), Some("echo first\necho second"));
}

#[test]
fn empty_sequence_item_appends_without_a_blank_line() {
    let source = "\
jobs:
  build:
    steps:
      - uses: actions/cache@v4
        with:
          path:
            - \"\"
            - .cache/widgets
";
    let jobs = walk_steps(source, false);
    assert_eq!(value(&jobs[0].steps[0], "path"), Some(".cache/widgets"));
}

#[test]
fn job_key_line_locates_direct_job_keys_and_falls_back_to_job_line() {
    let source = "\
jobs:
  call:
    uses: org/repo/.github/workflows/reuse.yml@main
    with:
      mode: fast
";
    assert_eq!(job_key_line(source, "call", &["uses"]), 3);
    assert_eq!(job_key_line(source, "call", &["missing"]), 2);
    assert_eq!(job_key_line(source, "unknown", &["uses"]), 1);
    assert_eq!(job_key_line("jobs: [", "call", &["uses"]), 1);
    assert_eq!(job_key_line("name: only\n", "call", &["uses"]), 1);
    let empty = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/empty-workflow.yml"
    ));
    assert_eq!(job_key_line(empty, "call", &["uses"]), 1);
    let aliased_job = "defs:\n  j: &j\n    uses: a/b@v1\njobs:\n  call: *j\n";
    assert_eq!(job_key_line(aliased_job, "call", &["uses"]), 5);
}

#[test]
fn walk_steps_handles_aliases_invalid_yaml_and_plain_dash_paths() {
    assert!(walk_steps("jobs: [", false).is_empty());
    assert!(walk_steps("", false).is_empty());
    assert!(walk_steps("runs:\n  using: composite\n", true).is_empty());
    assert!(walk_steps("jobs: plain\n", false).is_empty());
    let aliased = "\
defs:
  s: &s
    run: echo hi
  w: &w
    path: ---
jobs:
  a:
    steps:
      - *s
      - plain-step
      - uses: actions/cache@v4
        with: *w
      - uses: actions/cache@v4
        with:
          path: ---
          key: *w
";
    let jobs = walk_steps(aliased, false);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].steps.len(), 4);
    assert_eq!(value(&jobs[0].steps[3], "path"), Some("---"));
    assert!(value(&jobs[0].steps[3], "key").is_none());
}

#[test]
fn scalar_alias_uses_the_flow_step_location() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/flow-scalar-alias.yml"
    ));
    let jobs = walk_steps(source, false);
    assert_eq!(value(&jobs[0].steps[0], "path"), Some(".cache/widgets"));
    assert_eq!(
        first_input_key_line(source, "unit", 0, "path", &["uses"]),
        4
    );
    let alias = &jobs[0].steps[1];
    assert_eq!(value(alias, "path"), Some(".cache/other"));
    assert_eq!(value(alias, "key"), Some("other"));
    assert_eq!(value(alias, "restore-keys"), Some("other-"));
    assert!(alias
        .inputs
        .iter()
        .all(|field| field.line == 5 && field.value_line == 5));

    let sequence = &jobs[0].steps[2];
    assert_eq!(value(sequence, "path"), Some(".cache/widgets"));
    assert_eq!(value(sequence, "key"), Some("widgets-"));
    assert_eq!(value(sequence, "restore-keys"), Some("widgets-\nfallback-"));
    assert_eq!(value(&jobs[0].steps[3], "path"), Some(".cache/other"));
    assert_eq!(value(&jobs[0].steps[4], "path"), None);
}

#[test]
fn walk_steps_skips_unsupported_shapes_without_losing_step_positions() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/workflow-step-shapes.yml"
    ));
    let jobs = walk_steps(source, false);
    assert_eq!(
        jobs.iter().map(|job| job.name.as_str()).collect::<Vec<_>>(),
        ["aliased", "invalid", "build"]
    );
    assert!(jobs[0].steps.is_empty());
    assert!(jobs[1].steps.is_empty());
    let steps = &jobs[2].steps;
    assert_eq!(
        steps.iter().map(|step| step.line).collect::<Vec<_>>(),
        [13, 14, 19, 20]
    );
    assert!(steps[0].fields.is_empty());
    assert_eq!(value(&steps[1], "123"), None);
    assert_eq!(value(&steps[1], "false"), None);
    assert_eq!(value(&steps[1], "run"), Some("echo kept"));
    assert_eq!(value(&steps[1], "path"), Some(".cache/build"));
    assert_eq!(value(&steps[2], "path"), Some(".cache/shared"));
    assert_eq!(steps[2].inputs[0].value_line, 19);
    assert_eq!(value(&steps[3], "path"), None);
}

#[test]
fn yaml_plain_decodes_escaped_quotes_and_trailing_comments() {
    assert_eq!(yaml_plain("'it''s #1'"), "it's #1");
    assert_eq!(yaml_plain("'it''s.lock'"), "it's.lock");
    assert_eq!(yaml_plain("'it''s.lock' # trailing"), "it's.lock");
    assert_eq!(yaml_plain("\"widgets\\\"lock\""), "widgets\\\"lock");
    assert_eq!(
        yaml_plain("\"cache\\\\widgets # suffix\" # trailing"),
        "cache\\\\widgets # suffix"
    );
    assert_eq!(yaml_plain("plain # comment"), "plain");
}
