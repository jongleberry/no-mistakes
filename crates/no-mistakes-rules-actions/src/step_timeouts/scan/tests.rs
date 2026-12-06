use super::super::options::{compile_options, CompiledOptions, Options};
use super::{append_duplicate_allows, check_parsed};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use std::path::{Path, PathBuf};

fn fixture_ci(scenario: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-step-timeouts/fixture")
        .join(scenario)
        .join(".github/workflows/ci.yml");
    std::fs::read_to_string(path).unwrap()
}

fn compile(yaml: &str, unanalyzable: Unanalyzable) -> CompiledOptions {
    let opts: Options = serde_yaml::from_str(yaml).unwrap();
    compile_options(opts, unanalyzable, false).unwrap()
}

fn scan_fixture(scenario: &str, yaml: &str, unanalyzable: Unanalyzable) -> AnalysisDiagnostics {
    let rel = ".github/workflows/ci.yml";
    let source = fixture_ci(scenario);
    let value: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
    let opts = compile(yaml, unanalyzable);
    let mut diag = check_parsed(rel, &source, &value, &opts);
    append_duplicate_allows(rel, &opts, &mut diag);
    diag
}

#[test]
fn allow_without_override_still_enforces_the_global_cap() {
    let diag = scan_fixture(
        "action-caps",
        r#"
maxMinutes: 5
onlyConfiguredActions: true
actionCaps:
  - uses: actions/setup-node
    maxMinutes: 5
allow:
  - step: .github/workflows/ci.yml#build#dynamic-slow
    reason: pinned upstream
"#,
        Unanalyzable::Advise,
    );
    assert!(
        diag.findings
            .iter()
            .any(|finding| finding.message.contains("over the 5-minute cap")
                && finding.message.contains("dynamic-slow")),
        "{:?}",
        diag.findings
    );
}

#[test]
fn equal_allow_cap_counts_as_used_when_it_suppresses_a_dynamic_action() {
    let diag = scan_fixture(
        "action-caps",
        r#"
maxMinutes: 10
actionCaps:
  - uses: actions/setup-node
    maxMinutes: 5
allow:
  - step: .github/workflows/ci.yml#build#dynamic-slow
    reason: pinned upstream
    maxMinutes: 10
"#,
        Unanalyzable::Advise,
    );
    assert!(
        diag.findings
            .iter()
            .all(|finding| !finding.message.contains("stale")),
        "{:?}",
        diag.findings
    );
    assert!(
        diag.findings
            .iter()
            .chain(&diag.advisories)
            .all(|finding| !finding.message.contains("dynamic action")),
        "{:?} {:?}",
        diag.findings,
        diag.advisories
    );
}

#[test]
fn dynamic_uses_allow_entries_enforce_reason_and_max_minutes() {
    let diag = scan_fixture(
        "action-caps",
        r#"
onlyConfiguredActions: true
actionCaps:
  - uses: actions/setup-node
    maxMinutes: 5
allow:
  - step: .github/workflows/ci.yml#build#dynamic-slow
    reason: ""
    maxMinutes: 5
  - step: .github/workflows/ci.yml#build#dynamic-fast
    reason: "bounded setup"
    maxMinutes: 5
"#,
        Unanalyzable::Advise,
    );
    assert!(
        diag.findings
            .iter()
            .any(|f| f.message.contains("needs a reason") && f.message.contains("dynamic-slow")),
        "expected missing reason finding, got {:?}",
        diag.findings
    );
    assert!(
        diag.findings
            .iter()
            .any(|f| f.message.contains("over the 5-minute cap")
                && f.message.contains("dynamic-slow")),
        "expected cap finding for dynamic-slow, got {:?}",
        diag.findings
    );
    assert!(
        diag.findings
            .iter()
            .any(|f| f.message.contains("stale") && f.message.contains("dynamic-fast")),
        "dynamic-fast is within both default caps and its allow entry is redundant: {:?}",
        diag.findings
    );

    let unallowed = scan_fixture(
        "action-caps",
        r#"
onlyConfiguredActions: true
actionCaps:
  - uses: actions/setup-node
    maxMinutes: 5
  - uses: Owner/Repo/SubPath@v1
    maxMinutes: 3
  - uses: bare-action
    maxMinutes: 2
"#,
        Unanalyzable::Report,
    );
    assert!(
        unallowed
            .findings
            .iter()
            .any(|f| f.message.contains("uses dynamic action")),
        "expected unallowed dynamic-uses report, got {:?}",
        unallowed.findings
    );

    let without_cap = scan_fixture(
        "action-caps",
        "onlyConfiguredActions: true\nactionCaps: [{uses: 'actions/setup-node', maxMinutes: 5}]\nallow: [{step: '.github/workflows/ci.yml#build#dynamic-fast', reason: 'allowed'}]\n",
        Unanalyzable::Advise,
    );
    assert!(
        without_cap
            .findings
            .iter()
            .any(|f| f.message.contains("stale") && f.message.contains("dynamic-fast")),
        "{:?}",
        without_cap.findings
    );
}

#[test]
fn duplicate_allow_entries_report_against_matching_file() {
    let rel = ".github/workflows/ci.yml";
    let opts = compile(
        "allow: [{step: '.github/workflows/ci.yml#a#1', reason: dup}, {step: '.github/workflows/ci.yml#a#1', reason: dup}]",
        Unanalyzable::Advise,
    );
    let mut diag = AnalysisDiagnostics::default();
    append_duplicate_allows(rel, &opts, &mut diag);
    assert_eq!(diag.findings.len(), 1, "{:?}", diag.findings);
    assert!(diag.findings[0].message.contains("duplicate"));
}
