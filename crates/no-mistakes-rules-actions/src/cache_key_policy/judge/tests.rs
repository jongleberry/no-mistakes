use super::super::options::{CacheSpec, Options};
use super::super::scan::{analyze, Document, Job};
use super::judge;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

fn spec(path: &str, lockfile: &str, parts: &[&str]) -> CacheSpec {
    CacheSpec {
        path: path.into(),
        lockfile: lockfile.into(),
        key_parts: parts.iter().map(|part| (*part).to_string()).collect(),
    }
}

fn expect_jobs(text: &str) -> Vec<Job> {
    match analyze(text, false, &[]) {
        Document::Jobs(jobs) => jobs,
        other => panic!("expected jobs, got {other:?}"),
    }
}

fn judge_findings(
    file: &str,
    jobs: &[Job],
    options: &Options,
    message: Option<&str>,
    actions: &dyn Fn(&str) -> Option<String>,
) -> Vec<RuleFinding> {
    judge(
        file,
        jobs,
        options,
        actions,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(
            Unanalyzable::Report,
            message,
            None,
        ),
    )
    .findings
}

#[test]
fn forbidden_message_option_overrides_rule_message_without_clobbering_cache_findings() {
    let workflow = "\
name: Mixed
jobs:
  unit:
    steps:
      - uses: actions/cache@v4
        with:
          path: |
            .cache/widgets
            ~/.local/share/example-store
          key: widgets-shared
";
    let jobs = expect_jobs(workflow);
    let options = Options {
        caches: vec![spec(".cache/widgets", "widgets.lock", &["runner.os"])],
        forbidden_paths: vec!["~/.local/share/example-store".into()],
        forbidden_paths_message: Some("Forbidden store path.".into()),
        ..Options::default()
    };
    let findings = judge_findings(
        ".github/workflows/mixed.yml",
        &jobs,
        &options,
        Some("Rule-level fallback."),
        &|_| None,
    );
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.message == "Forbidden store path.")
            .count(),
        1,
        "{findings:?}"
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding
                .message
                .starts_with("Rule-level fallback. Cache key for "))
            .count(),
        2,
        "{findings:?}"
    );
}

#[test]
fn two_forbidden_paths_in_one_step_report_each_path_on_the_path_line() {
    let workflow = "\
name: Multi Forbidden
jobs:
  unit:
    steps:
      - uses: actions/cache@v4
        with:
          path: |
            ~/.local/share/example-store
            .cache/example-store
          key: store-${{ runner.os }}
";
    let jobs = expect_jobs(workflow);
    let options = Options {
        forbidden_paths: vec![
            "~/.local/share/example-store".into(),
            ".cache/example-store".into(),
        ],
        ..Options::default()
    };
    let findings = judge_findings(
        ".github/workflows/multi.yml",
        &jobs,
        &options,
        None,
        &|_| None,
    );
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(findings[0].line, 7);
    assert_eq!(findings[1].line, 7);
    assert!(findings[0]
        .message
        .contains("`~/.local/share/example-store`"));
    assert!(findings[1].message.contains("`.cache/example-store`"));
}

#[test]
fn composite_outputs_prove_only_a_declared_run_digest() {
    let workflow = "\
name: Widgets
jobs:
  unit:
    steps:
      - id: lock
        uses: ./.github/actions/lock-digest
      - uses: actions/cache@v4
        with:
          path: .cache/widgets
          key: widgets-${{ runner.os }}-${{ runner.arch }}-${{ steps.lock.outputs.digest }}
";
    let action = "\
name: Lock digest
outputs:
  digest:
    value: ${{ steps.lock.outputs.digest }}
runs:
  using: composite
  steps:
    - id: lock
      run: |
        digest=$(sha256sum widgets.lock)
        echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"
";
    let jobs = expect_jobs(workflow);
    let options = Options {
        caches: vec![spec(
            ".cache/widgets",
            "widgets.lock",
            &["runner.os", "runner.arch"],
        )],
        ..Options::default()
    };
    assert!(judge_findings("ci.yml", &jobs, &options, None, &|uses| {
        (uses == "./.github/actions/lock-digest").then(|| action.to_string())
    })
    .is_empty());
    assert_eq!(
        judge_findings("ci.yml", &jobs, &options, None, &|_| None).len(),
        1
    );
    let constant = action.replace(
        "digest=$(sha256sum widgets.lock)\n        echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"",
        "echo \"digest=constant\" >> \"$GITHUB_OUTPUT\"",
    );
    assert_eq!(
        judge_findings("ci.yml", &jobs, &options, None, &|_| Some(constant.clone())).len(),
        1
    );
    assert_eq!(
        judge_findings("ci.yml", &jobs, &options, None, &|_| Some(":\n".into())).len(),
        1
    );
    let node = action.replace("using: composite", "using: node20");
    assert_eq!(
        judge_findings("ci.yml", &jobs, &options, None, &|_| Some(node.clone())).len(),
        1
    );
    let unnamed = action.replace(
        "value: ${{ steps.lock.outputs.digest }}",
        "description: note",
    );
    assert_eq!(
        judge_findings("ci.yml", &jobs, &options, None, &|_| Some(unnamed.clone())).len(),
        1
    );
}
