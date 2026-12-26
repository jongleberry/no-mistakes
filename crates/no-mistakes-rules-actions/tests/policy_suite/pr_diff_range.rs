use crate::common::{rule_fixture_root, suppress_findings};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_actions::pr_diff_range::{options, runs, RULE_ID};
use serde_yaml::Value;

fn run_files(
    scenario: &str,
    files: &[&str],
    opts: &options::CompiledOptions,
    policy: Unanalyzable,
    suppress: bool,
) -> AnalysisDiagnostics {
    let root = rule_fixture_root(RULE_ID).join(scenario);
    let mut out = AnalysisDiagnostics::default();
    for file in files {
        let rel = format!(".github/workflows/{file}");
        let source = std::fs::read_to_string(root.join(&rel)).unwrap();
        let trimmed = source.trim_start_matches('\u{feff}');
        let value: Value = serde_yaml::from_str(trimmed).unwrap();
        let (findings, undecidable) = runs::check_parsed(&rel, trimmed, &value, opts);
        out.findings.extend(findings);
        for row in undecidable {
            out.unanalyzable(policy, row);
        }
    }
    if suppress {
        suppress_findings(&root, &mut out.findings);
        suppress_findings(&root, &mut out.advisories);
    }
    out
}

#[test]
fn saved_fixtures_report_only_unsound_ranges() {
    let opts = options::compile(&options::Options::default()).unwrap();
    let report = run_files(
        "report",
        &["paired.yml", "pull.yml", "queue.yml"],
        &opts,
        Unanalyzable::Report,
        true,
    );
    assert_eq!(report.findings.len(), 6, "{:?}", report.findings);

    let pass = run_files(
        "pass",
        &["pass.yml", "pull-only.yml", "push.yml"],
        &opts,
        Unanalyzable::Report,
        true,
    );
    assert_eq!(pass.findings.len(), 0, "{:?}", pass.findings);
}

#[test]
fn consistent_revision_pairs_unanalyzable_and_option_validation() {
    let strict_opts = options::compile(
        &serde_yaml::from_str::<options::Options>("requireConsistentRevisionPairs: true\n")
            .unwrap(),
    )
    .unwrap();
    let strict_out = run_files(
        "consistent-pairs",
        &["unanalyzable.yml"],
        &strict_opts,
        Unanalyzable::Report,
        false,
    );
    assert_eq!(strict_out.findings.len(), 2, "{:?}", strict_out.findings);
    assert!(strict_out.advisories.is_empty());

    let bad: options::Options =
        serde_yaml::from_str("revisionPairs:\n  - baseEnv: BASE\n    headEnv: BASE\n").unwrap();
    assert!(options::compile(&bad).is_err());
}

#[test]
fn printed_flags_fixture_reports_no_findings_or_advisories() {
    let opts = options::compile(
        &serde_yaml::from_str::<options::Options>(
            "requireConsistentRevisionPairs: true\nrevisionPairs:\n  - baseEnv: DIFF_BASE\n    headEnv: DIFF_HEAD\n  - baseInput: base-rev\n    headInput: head-rev\n  - baseFlag: --base\n    headFlag: --head\n",
        )
        .unwrap(),
    )
    .unwrap();
    let out = run_files(
        "printed-flags",
        &["demo.yml"],
        &opts,
        Unanalyzable::Report,
        false,
    );
    assert!(out.findings.is_empty(), "{:#?}", out.findings);
    assert!(out.advisories.is_empty(), "{:#?}", out.advisories);
}
