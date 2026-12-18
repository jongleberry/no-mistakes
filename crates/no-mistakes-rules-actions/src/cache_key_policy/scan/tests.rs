use super::super::judge::judge;
use super::super::options::{CacheSpec, Options};
use super::{analyze, Document, Job};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn expect_jobs(text: &str, action: bool) -> Vec<Job> {
    match analyze(text, action, &[]) {
        Document::Jobs(jobs) => jobs,
        Document::Invalid { line, detail } => panic!("invalid {line}: {detail}"),
        Document::Unaligned => panic!("unaligned"),
        Document::Ignored => panic!("ignored"),
    }
}

fn cache_uses(jobs: &[Job]) -> usize {
    jobs.iter()
        .flat_map(|job| &job.steps)
        .filter(|step| {
            step.uses
                .as_deref()
                .is_some_and(|uses| uses.contains("actions/cache"))
        })
        .count()
}

#[test]
fn ordinary_block_steps_keep_key_and_restore_text() {
    let shared = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/workflows/shared.yml"
    ));
    let jobs = expect_jobs(shared, false);
    let step = &jobs[0].steps[0];
    assert_eq!(step.key.as_ref().unwrap().value, "widgets-shared");
    assert_eq!(step.restore_keys.as_ref().unwrap().value, "widgets-");
    let flow_src = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/workflows/flow.yml"
    ));
    let flow = expect_jobs(flow_src, false);
    assert!(flow[0].steps[0].restore_keys.is_some());
    let action_src = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/actions/cache-widgets/action.yml"
    ));
    let action = expect_jobs(action_src, true);
    assert_eq!(action[0].steps.len(), 1);
}

#[test]
fn anchors_fail_closed_and_non_composite_actions_are_ignored() {
    let alias = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/workflows/alias.yml"
    ));
    match analyze(alias, false, &[".cache/widgets".to_string()]) {
        Document::Unaligned => {}
        other => panic!("expected alignment finding, got {other:?}"),
    }
    let node_action = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/actions/node-action/action.yml"
    ));
    match analyze(node_action, true, &[]) {
        Document::Ignored => {}
        other => panic!("expected ignored node action, got {other:?}"),
    }
}

const EDGE_WORKFLOW: &str = r#"---
name: Widgets
jobs:
  build:
    env:
      WIDGETS: 1
    steps:
      - id: lock
        run: |
          # widgets.lock

          cat widgets.lock # keep
          echo "digest=${digest}" >> "$GITHUB_OUTPUT"
      - id: "quoted"
        run: echo orders.lock
      - id: ""
        run: echo widgets.lock
      - id: bare
      - name: note
        env: |
          WIDGETS=1
        with: inline
      - uses: actions/cache/restore@v4
        with: { path: ./.cache/widgets/, key: "  ", restore-keys: "   " }
        timeout-minutes: 5
      - uses: actions/cache@v4
        with:
          path:
            - .cache/widgets
            - ".cache/orders"
          key: widgets-${{ runner.os }}-${{ runner.arch }}
          restore-keys:
            - widgets-
          extra: ignored
          note: |
            keep
      - uses: actions/checkout@v4
      # between
    outputs:
      digest: ${{ steps.lock.outputs.digest }}
  pack:
    steps:
      - uses: actions/checkout@v4
...
"#;

#[test]
fn block_scalars_flow_with_and_blank_restore_keys_keep_their_text() {
    let jobs = match analyze(EDGE_WORKFLOW, false, &[]) {
        Document::Jobs(jobs) => jobs,
        other => panic!("expected jobs, got {other:?}"),
    };
    assert_eq!(jobs.len(), 2);
    let steps = &jobs[0].steps;
    assert_eq!(steps.len(), 8, "{steps:?}");
    assert_eq!(
        steps[0].run.as_deref(),
        Some("# widgets.lock\n\ncat widgets.lock # keep\necho \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"")
    );
    assert_eq!(steps[1].id.as_deref(), Some("quoted"));
    assert_eq!(steps[2].id.as_deref(), Some(""));
    assert_eq!(steps[3].id.as_deref(), Some("bare"));
    assert!(steps[3].run.is_none());
    assert!(steps[4].uses.is_none());
    assert_eq!(steps[5].key.as_ref().unwrap().value, "  ");
    assert_eq!(steps[5].restore_keys.as_ref().unwrap().value, "   ");
    assert_eq!(
        steps[6].path.as_ref().unwrap().value,
        ".cache/widgets\n.cache/orders"
    );
    assert_eq!(steps[6].restore_keys.as_ref().unwrap().value, "widgets-");
    assert_eq!(steps[7].uses.as_deref(), Some("actions/checkout@v4"));

    let opts = Options {
        caches: vec![CacheSpec {
            path: ".cache/widgets".into(),
            lockfile: "widgets.lock".into(),
            key_parts: vec!["runner.os".into(), "runner.arch".into()],
        }],
        ..Options::default()
    };
    let findings = judge(
        "ci.yml",
        &jobs,
        &opts,
        &|_| None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    )
    .findings;
    let messages: Vec<_> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    assert!(
        messages
            .iter()
            .any(|message| message.contains("has no key")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| message.contains("does not prove a digest")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| message.contains("sets restore-keys")),
        "{messages:?}"
    );
    assert_eq!(findings.len(), 3, "{messages:?}");
}

#[test]
fn invalid_collection_reports_the_parser_line() {
    match analyze(
        "---\n\nsteps:\njobs:\n  build:\n    - not-a-step\n    steps:\n      name: early\n      - uses: actions/checkout@v4\n        - nested\n      key: sibling\n- stray\n...\n",
        false,
        &[],
    ) {
        Document::Invalid { line, .. } => assert_eq!(line, 7),
        other => panic!("expected invalid yaml, got {other:?}"),
    }
}

#[test]
fn misaligned_documents_expose_every_serde_path_shape() {
    let shapes = "\
name: Widgets
jobs:
  build:
    steps:
      - &cache
        uses: actions/cache@v4
        with:
          path: .cache/widgets
          key: widgets
      - *cache
      - uses: actions/checkout@v4
      - uses: actions/cache@v4
        with:
          key: widgets
      - uses: actions/cache@v4
        with:
          path:
            - .cache/widgets
            - 4
          key: widgets
      - uses: actions/cache@v4
        with:
          path: { nested: 1 }
          key: widgets
  note:
    steps: plain
";
    match analyze(shapes, false, &[]) {
        Document::Jobs(jobs) => assert_eq!(cache_uses(&jobs), 4, "{jobs:?}"),
        other => panic!("expected jobs when nothing is configured, got {other:?}"),
    }
    assert!(matches!(
        analyze(shapes, false, &["missing".to_string()]),
        Document::Jobs(_)
    ));
    assert!(matches!(
        analyze(shapes, false, &[".cache/widgets".to_string()]),
        Document::Unaligned
    ));

    let composite = "\
name: Widgets
runs:
  using: composite
  steps:
    - &cache
      uses: actions/cache@v4
      with:
        path: .cache/widgets
    - *cache
";
    match analyze(composite, true, &[]) {
        Document::Jobs(jobs) => assert_eq!(cache_uses(&jobs), 1, "{jobs:?}"),
        other => panic!("expected composite jobs, got {other:?}"),
    }
    assert!(matches!(
        analyze(composite, true, &[".cache/widgets".to_string()]),
        Document::Unaligned
    ));
}
