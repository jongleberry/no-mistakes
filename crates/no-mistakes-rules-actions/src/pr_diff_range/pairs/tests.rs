use super::{check_env_pairs, PairContext, PairOutput};
use crate::pr_diff_range::checkout::CheckoutState;
use crate::pr_diff_range::options::{compile, CompiledOptions, CompiledRevisionPair, Options};
use crate::pr_diff_range::runs::tests::check_source_with_options;
use serde_yaml::Value;
use std::cell::OnceCell;
use std::collections::BTreeMap;

const WF: &str = ".github/workflows/ci.yml";

fn compile_yaml(yaml: &str) -> CompiledOptions {
    let opts: Options = serde_yaml::from_str(yaml).unwrap();
    compile(&opts).unwrap()
}

fn check(opts_yaml: &str, workflow_yaml: &str) -> (Vec<String>, Vec<String>) {
    let opts = compile_yaml(opts_yaml);
    let (findings, undecidable) = check_source_with_options(WF, workflow_yaml, &opts);
    (
        findings.into_iter().map(|f| f.message).collect(),
        undecidable.into_iter().map(|f| f.message).collect(),
    )
}

#[test]
fn check_env_pairs_reports_mismatched_pair_directly() {
    let doc = OnceCell::new();
    let ctx = PairContext {
        rel: WF,
        source: "env:\n  DIFF_BASE: ${{ github.event.pull_request.base.sha }}\n  DIFF_HEAD: ${{ github.sha }}\n",
        job: Some("a"),
        step_index: None,
        mixed: false,
        pull: true,
        queue: false,
        checkout: CheckoutState::initial(true, false),
        document: &doc,
        located: None,
    };
    let env_map: Value = serde_yaml::from_str(
        "DIFF_BASE: ${{ github.event.pull_request.base.sha }}\nDIFF_HEAD: ${{ github.sha }}\n",
    )
    .unwrap();
    let mut flat = BTreeMap::new();
    flat.insert(
        "DIFF_BASE".to_owned(),
        "${{ github.event.pull_request.base.sha }}".to_owned(),
    );
    flat.insert("DIFF_HEAD".to_owned(), "${{ github.sha }}".to_owned());
    let pairs = [CompiledRevisionPair::Env {
        base: "DIFF_BASE".to_owned(),
        head: "DIFF_HEAD".to_owned(),
    }];
    let mut findings = Vec::new();
    let mut undecidable = Vec::new();
    let mut out = PairOutput {
        findings: &mut findings,
        undecidable: &mut undecidable,
    };
    check_env_pairs(&ctx, Some(&env_map), &flat, &pairs, &mut out);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(undecidable.is_empty(), "{undecidable:#?}");
}

#[test]
fn consistent_pairs_allow_merge_commit_and_three_dot_pr_diffs() {
    let opts = "requireConsistentRevisionPairs: true";
    for workflow in [
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout/@v4\n      - run: git diff HEAD^1 HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n      - run: git diff HEAD HEAD^1\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n      - run: git diff HEAD^1 HEAD^2\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ''\n      - run: git diff HEAD^1 ${{ github.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: refs/pull/${{ github.event.pull_request.number }}/merge\n      - run: git diff HEAD~1 HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.sha }}\n      - run: git diff ${{ github.event.pull_request.base.sha }}...${{ github.event.pull_request.head.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.head.sha }}...${{ github.event.pull_request.base.sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha }} ${{ github.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff refs/remotes/origin/${{ github.base_ref }}...${{ github.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.event.pull_request.head.sha }}\n      - run: git diff ${{ github.event.pull_request.base.sha }}...HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.head_ref }}\n      - run: git diff origin/${{ github.event.pull_request.base.ref }}...HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: git diff origin/${{ github.base_ref }}...${{ github.event.pull_request.head.ref }}\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.base.sha || github.event.merge_group.base_sha }}...${{ github.event.pull_request.head.sha || github.event.merge_group.head_sha }}\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha || github.event.pull_request.base.sha }}...${{ github.event.merge_group.head_sha || github.event.pull_request.head.sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 HEAD\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 HEAD^2\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 ${{ github.event.merge_group.head_sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 ${{ github.sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.event.merge_group.head_sha }}\n      - run: git diff ${{ github.event.merge_group.base_sha }} HEAD\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha }} ${{ github.event.merge_group.head_sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: git diff foo bar\n",
    ] {
        let (findings, undecidable) = check(opts, workflow);
        assert!(findings.is_empty(), "{workflow}\n{findings:?}");
        assert!(undecidable.is_empty(), "{workflow}\n{undecidable:?}");
    }
}

#[test]
fn consistent_pairs_reject_mismatched_base_merge_and_checkout_pairs() {
    let opts = "requireConsistentRevisionPairs: true";
    for workflow in [
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff ${{ github.event.pull_request.base.sha }}...${{ github.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff ${{ github.event.pull_request.base.sha }} HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff origin/${{ github.base_ref }} ${{ github.event.pull_request.head.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff origin/${{ github.base_ref }} ${{ github.sha }}\n",
        "on: [pull_request, push]\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff origin/${{ github.base_ref }}...${{ github.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 ${{ github.event.pull_request.head.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.event.pull_request.head.ref }}\n      - run: git diff HEAD^1 HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.base_ref }}\n      - run: git diff HEAD^1 HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.event.pull_request.base.ref }}\n      - run: git diff ${{ github.event.pull_request.base.sha }} HEAD\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha }}...${{ github.event.pull_request.head.sha }}\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.base.sha }}...${{ github.event.merge_group.head_sha }}\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha }} ${{ github.sha }}\n",
        "on: [pull_request, merge_group]\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.base.sha || github.event.merge_group.base_sha }}...${{ github.event.pull_request.head.sha }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.base.sha }} origin/${{ github.base_ref }}\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.pull_request.head.sha }} ${{ github.sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.base_sha }} ${{ github.event.merge_group.base_sha }}\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - run: git diff ${{ github.event.merge_group.head_sha }} HEAD\n",
        "on: merge_group\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n      - run: git diff HEAD^1 ${{ github.event.pull_request.head.sha }}\n",
    ] {
        let (findings, _) = check(opts, workflow);
        assert!(!findings.is_empty(), "expected mismatch for:\n{workflow}");
    }
}

#[test]
fn configured_env_input_and_flag_revision_pairs_cover_scopes_and_edge_shapes() {
    let opts = r#"
revisionPairs:
  - baseEnv: DIFF_BASE
    headEnv: DIFF_HEAD
  - baseInput: base-rev
    headInput: head-rev
  - baseFlag: --base
    headFlag: --head
"#;
    let workflow = r#"
on: pull_request
env:
  DIFF_BASE: ${{ github.event.pull_request.base.sha }}
  DIFF_HEAD: ${{ github.sha }}
jobs:
  caller:
    uses: ./.github/workflows/callee.yml
    with:
      base-rev: ${{ github.event.pull_request.head.sha }}
      head-rev: ${{ github.event.pull_request.base.sha }}
  analyze:
    steps:
      - uses: actions/setup-node@v4
      - uses: actions/checkout@v4
        with:
          ref:
      - env:
          DIFF_BASE: origin/${{ github.base_ref }}
        run: |
          node scripts/check.mjs --base-extra x --base=HEAD^1 --base=HEAD^1 --head=HEAD --head=HEAD -- --base ignored
          node scripts/check.mjs --base HEAD^1 --base origin/${{ github.base_ref }} --head HEAD
          node scripts/check.mjs --base HEAD^1 --head HEAD --head ${{ github.sha }}
          node scripts/check.mjs --base= --head HEAD
          node scripts/check.mjs --base ${{ github.event.pull_request.base.sha }} --head
          node scripts/check.mjs --base "$UNSET_BASE" --head HEAD
          node scripts/check.mjs --base ${{ github.event.pull_request.base.sha || github.sha }} --head HEAD
      - uses: ./.github/actions/analyze
        with:
          base-rev: 123
          head-rev: 456
"#;
    let (findings, undecidable) = check(opts, workflow);
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert_eq!(undecidable.len(), 7, "{undecidable:#?}");

    let flag_only = "revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n";
    for unknown_checkout in [
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with: bad\n      - run: node x --base HEAD^1 --head HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: 123\n      - run: node x --base HEAD^1 --head HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: main\n      - run: node x --base HEAD^1 --head HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ inputs.ref }}\n      - run: node x --base HEAD^1 --head HEAD\n",
        "on: pull_request\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          '<<': { ref: main }\n      - run: node x --base HEAD^1 --head HEAD\n",
    ] {
        let (findings, undecidable) = check(flag_only, unknown_checkout);
        assert!(findings.is_empty(), "{unknown_checkout}\n{findings:#?}");
        assert_eq!(undecidable.len(), 1, "{unknown_checkout}\n{undecidable:#?}");
    }

    let non_mapping = r#"
on: pull_request
env: ${{ inputs.workflow_env }}
jobs:
  caller:
    uses: ./.github/workflows/callee.yml
    with: ${{ inputs.caller_with }}
  job_shapes:
    env:
    steps:
      - env: bad
        uses: ./.github/actions/analyze
        with:
      - uses: ./.github/actions/analyze
        with:
          '<<': { base-rev: HEAD^1 }
"#;
    let (findings, undecidable) = check(opts, non_mapping);
    assert!(findings.is_empty(), "{findings:#?}");
    assert_eq!(undecidable.len(), 4, "{undecidable:#?}");
    assert!(undecidable[0].contains("workflow (env)"));
    assert!(undecidable[1].contains("job `caller` (with)"));
    assert!(undecidable[2].contains("job `job_shapes` step 1 (env)"));
    assert!(undecidable[3].contains("job `job_shapes` step 2 (with)"));

    let (findings, undecidable) = check(flag_only, non_mapping);
    assert!(findings.is_empty(), "{findings:#?}");
    assert!(undecidable.is_empty(), "{undecidable:#?}");
}

#[test]
fn partial_pairs_and_missing_jobs_stay_quiet() {
    let env_only = "revisionPairs:\n  - baseEnv: DIFF_BASE\n    headEnv: DIFF_HEAD\n";
    let no_jobs =
        "on: pull_request\nenv:\n  DIFF_BASE: ${{ github.event.pull_request.base.sha }}\n";
    let (findings, undecidable) = check(env_only, no_jobs);
    assert!(findings.is_empty());
    assert!(undecidable.is_empty());

    let partial = r#"
on: pull_request
jobs:
  a:
    env:
      DIFF_BASE: ${{ github.event.pull_request.base.sha }}
    steps:
      - env:
          OTHER: 1
        uses: ./.github/actions/x
        with:
          base-rev: HEAD^1
      - run: echo ok
"#;
    let opts = "revisionPairs:\n  - baseEnv: DIFF_BASE\n    headEnv: DIFF_HEAD\n  - baseInput: base-rev\n    headInput: head-rev\n";
    let (findings, undecidable) = check(opts, partial);
    assert!(findings.is_empty());
    assert!(undecidable.is_empty());

    let bad_jobs = "on: pull_request\njobs: bad\n";
    let (findings, undecidable) = check(opts, bad_jobs);
    assert!(findings.is_empty());
    assert_eq!(undecidable.len(), 1, "{undecidable:#?}");
    assert!(undecidable[0].contains("workflow `jobs`"));

    let bad_shapes = r#"
on: pull_request
jobs:
  scalar_job: nope
  merged_job:
    '<<': { runs-on: ubuntu-latest }
  bad_steps:
    steps: nope
  step_shapes:
    steps:
      - nope
      - '<<': { run: echo ok }
"#;
    let (findings, undecidable) = check(opts, bad_shapes);
    assert!(findings.is_empty(), "{findings:#?}");
    assert_eq!(undecidable.len(), 5, "{undecidable:#?}");
    assert!(undecidable[0].contains("job `scalar_job`"));
    assert!(undecidable[1].contains("job `merged_job`"));
    assert!(undecidable[2].contains("job `bad_steps` `steps`"));
    assert!(undecidable[3].contains("job `step_shapes` step 1"));
    assert!(undecidable[4].contains("job `step_shapes` step 2"));
}

#[test]
fn nested_revision_flags() {
    let (findings, unknown) = check(
        "revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n",
        include_str!("../../../fixtures/nested-flags.yml"),
    );
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(unknown.is_empty());
}

#[test]
fn ignores_printed_revision_flags_in_direct_and_nested_commands() {
    let (findings, unknown) = check(
        "revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n",
        include_str!("../../../fixtures/printed-flags/ignored.yml"),
    );
    assert!(findings.is_empty(), "{findings:#?}");
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn reports_executed_revision_flags_including_pipes_and_eval() {
    let opts = compile_yaml("revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n");
    let (findings, unknown) = check_source_with_options(
        WF,
        include_str!("../../../fixtures/printed-flags/executed.yml"),
        &opts,
    );
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(
        lines,
        vec![
            6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 27, 29, 30, 31,
            32, 33
        ],
        "{findings:#?}"
    );
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn reports_unmodeled_shell_fed_formatting_as_unanalyzable() {
    let opts = compile_yaml("revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n");
    let (findings, unknown) = check_source_with_options(
        WF,
        include_str!("../../../fixtures/printed-flags/unanalyzable.yml"),
        &opts,
    );
    assert!(findings.is_empty(), "{findings:#?}");
    let lines: Vec<_> = unknown.iter().map(|item| item.line).collect();
    assert_eq!(
        lines,
        vec![6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24],
        "{unknown:#?}"
    );
}

#[test]
fn reports_executed_printer_output_across_substitutions_groups_redirects_and_xargs() {
    let opts = compile_yaml("revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n");
    let (findings, unknown) = check_source_with_options(
        WF,
        include_str!("../../../fixtures/printed-flags/consumed-printers.yml"),
        &opts,
    );
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(
        lines,
        vec![
            6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 17, 19, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
            32, 33, 34, 35
        ],
        "{findings:#?}"
    );
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn retains_direct_git_diff_with_incidental_eval_path_argument() {
    let (findings, unknown) = check_source_with_options(
        WF,
        include_str!("../../../fixtures/printed-flags/incidental-nested.yml"),
        &CompiledOptions::default(),
    );
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, vec![6], "{findings:#?}");
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn shell_input_behind_ordinary_launchers_is_read() {
    let opts = "revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n";
    for consumer in [
        "retry 3 sh",
        "docker run -i ghcr.io/acme/runner:1 sh",
        "kubectl exec -i pod -- sh",
        "docker exec -i -- container sh",
    ] {
        let (findings, unknown) = check(
            opts,
            &format!(
                "on: pull_request\njobs:\n  diff:\n    steps:\n      - run: printf 'check --base ${{{{ github.sha }}}} --head ${{{{ github.event.pull_request.base.sha }}}}\\n' | {consumer}\n",
            ),
        );
        assert_eq!(findings.len(), 1, "{consumer}\n{findings:#?}\n{unknown:#?}");
        assert!(unknown.is_empty(), "{consumer}\n{unknown:#?}");
    }
}

#[test]
fn transformed_pipeline_input_to_a_shell_is_undecidable() {
    let (findings, unknown) = check(
        "revisionPairs:\n  - baseFlag: --base\n    headFlag: --head\n",
        concat!(
            "on: pull_request\njobs:\n  diff:\n    steps:\n",
            "      - run: printf 'check --base ${{ github.event.pull_request.base.sha }} --head ${{ github.sha }}\\n' | sort | sh\n",
        ),
    );
    assert!(findings.is_empty(), "{findings:#?}");
    assert_eq!(unknown.len(), 1, "{unknown:#?}");
    assert!(
        unknown[0].contains("shell-fed formatting or nested script syntax"),
        "{unknown:#?}"
    );
}
