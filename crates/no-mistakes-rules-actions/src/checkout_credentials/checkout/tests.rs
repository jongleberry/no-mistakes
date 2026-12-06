use super::super::RULE_ID;
use super::analyze_with_default_branch;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn check(rel: &str, source: &str) -> Vec<RuleFinding> {
    analyze_with_default_branch(rel, source, false, Unanalyzable::Ignore, None).findings
}

fn findings(source: &str, assume: bool) -> Vec<RuleFinding> {
    analyze_with_default_branch(WORKFLOW, source, assume, Unanalyzable::Ignore, None).findings
}

#[test]
fn unproven_or_structural_documents_do_not_flag() {
    let silent = [
        "name: ci\n",
        "- just\n",
        "on: push\njobs: []\n",
        "on: push\njobs:\n  build: hello\n",
        "on: push\njobs:\n  build:\n    permissions:\n      contents: write\n    steps: {}\n",
        "on: 1\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n",
        "on: true\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n",
        "on:\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n",
    ];
    for source in silent {
        assert!(check(WORKFLOW, source).is_empty(), "{source}");
    }
}

#[test]
fn proven_checkouts_keep_step_identity_and_real_uses_lines() {
    let source = "\
name: ci
on: push
uses: actions/checkout@v4
jobs:
  build:
    permissions:
      contents: write
    steps:
      - uses: 4
      - # kept
        uses: actions/setup-node@v4
      - uses: \"plain\"
      - run: |
          echo uses: actions/checkout@v4
      - uses: actions/checkout@v4
";
    let findings = check(WORKFLOW, source);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let line = source
        .lines()
        .position(|line| line.trim_start().starts_with("- uses: actions/checkout@v4"))
        .unwrap()
        + 1;
    assert_eq!(findings[0].line, line);
    assert_eq!(findings[0].target.as_deref(), Some("build"));
    assert!(findings[0].message.contains("step 5"));
    assert!(findings[0]
        .message
        .contains("persist-credentials is not false"));
    assert!(findings[0].message.contains("actions/checkout"));
    assert_eq!(findings[0].rule, RULE_ID);

    let bom = format!("\u{feff}{source}");
    let bom_findings = check(WORKFLOW, &bom);
    assert_eq!(bom_findings.len(), 1, "{bom_findings:?}");
    assert_eq!(bom_findings[0].target.as_deref(), Some("build"));

    let flow = "\
on: push
permissions: {contents: write}
jobs: {build: {steps: [{uses: actions/checkout@v4}, {uses: actions/checkout@v4}]}}
";
    let flow_findings = check(WORKFLOW, flow);
    assert_eq!(flow_findings.len(), 2, "{flow_findings:?}");
    assert!(flow_findings.iter().all(|finding| finding.line == 1));
    assert!(flow_findings[0].message.contains("step 1"));
    assert!(flow_findings[1].message.contains("step 2"));

    let braced = "\
on: push
jobs:
  build:
    permissions:
      contents: write
    steps:
      - {uses: actions/checkout@v4}
";
    let braced_findings = check(WORKFLOW, braced);
    assert_eq!(braced_findings.len(), 1, "{braced_findings:?}");
    assert_eq!(braced_findings[0].line, 1);
}

#[test]
fn compact_crlf_workflow_keeps_each_uses_line() {
    let source = "on: push
permissions: write-all
jobs:
  a:
    runs-on: ubuntu-latest
    steps:
    - run: echo hi
    - uses: actions/checkout@v4
  b:
    runs-on: ubuntu-latest
    steps:
      - run: echo
      - uses: actions/checkout@v4
"
    .replace('\n', "\r\n");
    let findings = check(WORKFLOW, &source);
    let mut expected: Vec<_> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("uses: actions/checkout"))
        .map(|(index, _)| index + 1)
        .collect();
    let mut got: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    got.sort_unstable();
    expected.sort_unstable();
    assert_eq!(got, expected);
}

#[test]
fn missing_permissions_stay_silent_unless_the_option_is_set() {
    let push = "\
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
";
    assert!(findings(push, false).is_empty());
    let flagged = findings(push, true);
    assert_eq!(flagged.len(), 1, "{flagged:?}");
    assert!(flagged[0].message.contains("assumeWriteWhenUnspecified"));
    assert_eq!(flagged[0].line, 6);

    let callable = "\
on: workflow_call
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
";
    assert!(findings(callable, false).is_empty());
    let assumed = findings(callable, true);
    assert_eq!(assumed.len(), 1, "{assumed:?}");
    assert!(assumed[0].message.contains("assumeWriteWhenUnspecified"));
}

#[test]
fn the_option_does_not_override_an_explicit_grant_or_token() {
    let callable_write = "\
on: workflow_call
permissions:
  contents: write
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
";
    for assume in [false, true] {
        let bound = findings(callable_write, assume);
        assert_eq!(bound.len(), 1, "{bound:?}");
        assert!(bound[0].message.contains("declared permissions may allow"));
    }

    let read = "\
on: push
permissions:
  contents: read
jobs:
  build:
    steps:
      - uses: actions/checkout@v4
";
    assert!(findings(read, true).is_empty());

    let token = "\
on: push
jobs:
  build:
    steps:
      - uses: actions/checkout@v4
        with:
          token: ${{ secrets.RELEASE_PAT }}
";
    assert!(findings(token, true).is_empty());

    let proven = findings(
        "\
on: push
permissions:
  contents: write
jobs:
  build:
    steps:
      - uses: actions/checkout@v4
",
        true,
    );
    assert_eq!(proven.len(), 1, "{proven:?}");
    assert!(proven[0]
        .message
        .contains("workflow permissions grant contents: write"));
    assert!(!proven[0].message.contains("assumeWriteWhenUnspecified"));
}

#[test]
fn pull_request_target_ref_and_default_branch_checks() {
    let base_branch = "\
on: pull_request_target
permissions:
  contents: read
jobs:
  build:
    steps:
      - uses: actions/checkout@v4
        with:
          ref: main
          persist-credentials: false
";
    assert!(analyze_with_default_branch(
        WORKFLOW,
        base_branch,
        false,
        Unanalyzable::Report,
        Some("main"),
    )
    .findings
    .is_empty());
    let unknown_branch =
        analyze_with_default_branch(WORKFLOW, base_branch, false, Unanalyzable::Report, None);
    assert_eq!(unknown_branch.findings.len(), 1);
    assert!(unknown_branch.findings[0]
        .message
        .contains("pull_request_target"));
}
