use crate::common::{
    load_rule_config, rel_slash, rule_fixture_root, sort_findings, suppress_findings, walk_files,
};
use crate::gha_kind;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::checkout_credentials::{analyze_with_default_branch, RULE_ID};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct CheckoutOptions {
    assume_write_when_unspecified: bool,
    default_branch: Option<String>,
}

fn step_of(message: &str) -> usize {
    message
        .split("step ")
        .nth(1)
        .and_then(|rest| rest.split([' ', '`']).next())
        .and_then(|step| step.parse().ok())
        .unwrap_or(0)
}

fn nth_line(text: &str, line: usize) -> &str {
    text.lines().nth(line - 1).expect("line")
}

fn run_dir(
    root: &Path,
    config_file: &str,
    policy_override: Option<Unanalyzable>,
    suppress: bool,
) -> AnalysisDiagnostics {
    let (opts, _, cfg_policy): (CheckoutOptions, _, _) =
        load_rule_config(&root.join(config_file), RULE_ID);
    let policy = policy_override.unwrap_or(cfg_policy);
    let mut out = AnalysisDiagnostics::default();
    for path in walk_files(root) {
        let rel = rel_slash(root, &path);
        if gha_kind(&rel) != Some(false) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        out.append(analyze_with_default_branch(
            &rel,
            &source,
            opts.assume_write_when_unspecified,
            policy,
            opts.default_branch.as_deref(),
        ));
    }
    if suppress {
        suppress_findings(root, &mut out.findings);
        suppress_findings(root, &mut out.advisories);
    }
    sort_findings(&mut out.findings);
    sort_findings(&mut out.advisories);
    out
}

fn finding_ids(findings: &[RuleFinding]) -> Vec<String> {
    let mut got: Vec<String> = findings
        .iter()
        .map(|finding| {
            let file = Path::new(&finding.file)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            format!("{file}:{}", finding.target.as_deref().unwrap_or(""))
        })
        .collect();
    got.sort();
    got
}

fn assert_checkout_lines(root: &Path, findings: &[RuleFinding]) {
    for finding in findings {
        let line = std::fs::read_to_string(root.join(&finding.file))
            .unwrap()
            .lines()
            .nth(finding.line - 1)
            .unwrap_or("")
            .to_string();
        assert!(
            line.contains("uses: actions/checkout@v4"),
            "{line} for {}",
            finding.file
        );
    }
}

fn identities(findings: &[RuleFinding], needle: &str) -> Vec<String> {
    let mut result: Vec<_> = findings
        .iter()
        .filter(|finding| finding.message.contains(needle))
        .map(|finding| {
            let file = Path::new(&finding.file)
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap();
            let step = finding
                .message
                .split("step ")
                .nth(1)
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .trim_end_matches(':');
            format!("{file}:{step}")
        })
        .collect();
    result.sort();
    result
}

#[test]
fn ignore_policy_preserves_definite_persisted_write_findings() {
    let root = rule_fixture_root(RULE_ID).join("fail");
    let findings = run_dir(&root, ".no-mistakes.yml", None, false).findings;
    for finding in &findings {
        if finding.line == 1 {
            continue;
        }
        let text = std::fs::read_to_string(root.join(&finding.file)).unwrap();
        let line = nth_line(&text, finding.line);
        assert!(
            line.contains("uses:")
                && (line.contains("actions/checkout")
                    || line.contains("Actions/Checkout")
                    || line.contains("uses: >-"))
                && !line.trim_start().starts_with("echo"),
            "{}:{} `{line}`",
            finding.file,
            finding.line
        );
    }
    let compact = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let shape = std::fs::read_to_string(root.join(".github/workflows/shape.yml")).unwrap();
    let located = |file: &str, job: &str, step: usize| {
        findings
            .iter()
            .find(|finding| {
                finding.file.ends_with(file)
                    && finding.target.as_deref() == Some(job)
                    && step_of(&finding.message) == step
            })
            .unwrap_or_else(|| panic!("missing {file} {job} step {step}"))
            .line
    };
    assert!(nth_line(&compact, located("compact.yml", "a", 2)).starts_with("    - uses:"));
    assert!(nth_line(&compact, located("compact.yml", "b", 2)).starts_with("      - uses:"));
    assert_eq!(
        nth_line(&shape, located("shape.yml", "quoted-trap", 2)).trim(),
        "- uses: actions/checkout@v4"
    );
    assert!(nth_line(&shape, located("shape.yml", "folded", 1)).contains("uses: >-"));
    assert_eq!(
        nth_line(&shape, located("shape.yml", "mixed", 2)).trim(),
        "- uses: actions/checkout@v4"
    );
    assert!(
        nth_line(&shape, located("shape.yml", "capitalized", 1)).contains("Actions/Checkout@v4")
    );

    let flow_root = rule_fixture_root(RULE_ID).join("flow");
    let flow_findings = run_dir(&flow_root, ".no-mistakes.yml", None, false).findings;
    let flow = std::fs::read_to_string(flow_root.join(".github/workflows/ci.yml")).unwrap();
    assert!(
        flow_findings
            .iter()
            .any(|finding| { !nth_line(&flow, finding.line).contains("actions/checkout") }),
        "the flow finding line is not the uses text"
    );
}

#[test]
fn saved_fixture_keeps_declared_bounds_and_optional_unspecified_assumptions() {
    let root = rule_fixture_root(RULE_ID).join("assume-unspecified");
    let findings = run_dir(&root, ".no-mistakes.yml", None, false).findings;
    assert_eq!(
        finding_ids(&findings),
        vec![
            "callable-write.yml:build".to_string(),
            "callable.yml:build".to_string(),
            "missing.yml:build".to_string(),
            "suppressed.yml:build".to_string(),
            "write.yml:build".to_string(),
        ]
    );
    assert_checkout_lines(&root, &findings);
    for finding in &findings {
        if finding.file.ends_with("write.yml") {
            assert!(finding
                .message
                .contains("workflow permissions grant contents: write"));
            assert!(!finding.message.contains("assumeWriteWhenUnspecified"));
        } else {
            assert!(finding.message.contains("assumeWriteWhenUnspecified"));
        }
    }
    let off_findings = run_dir(&root, ".no-mistakes.off.yml", None, false).findings;
    assert_checkout_lines(&root, &off_findings);

    let filtered = run_dir(&root, ".no-mistakes.yml", None, true).findings;
    assert!(filtered
        .iter()
        .all(|finding| !finding.file.ends_with("suppressed.yml")));
    assert_eq!(filtered.len() + 1, findings.len());
}

#[test]
fn checkout_uses_variants_are_classified_from_saved_workflow() {
    let root = rule_fixture_root(RULE_ID).join("3304-uses");
    let findings = run_dir(&root, ".no-mistakes.yml", None, false).findings;
    assert_eq!(findings.len(), 4, "{findings:?}");
    let mut targets: Vec<_> = findings
        .iter()
        .map(|finding| finding.target.as_deref().unwrap())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["case", "comment", "quoted", "slash"]);
    assert!(findings
        .iter()
        .all(|finding| finding.file == ".github/workflows/ci.yml"));
}

#[test]
fn default_policy_reports_and_advise_separates_both_channels() {
    let root = rule_fixture_root(RULE_ID).join("unanalyzable");
    let output = run_dir(&root, ".no-mistakes.yml", None, false);
    assert_eq!(
        output.findings.len(),
        26,
        "{:?} {:?}",
        output.findings,
        output.advisories
    );
    assert!(output.advisories.is_empty());

    let advised = run_dir(&root, ".no-mistakes.yml", Some(Unanalyzable::Advise), false);
    assert_eq!(advised.findings.len(), 2);
    assert_eq!(advised.advisories.len(), 24);
}

#[test]
fn saved_bounds_stay_definite_across_policies_and_suppressions() {
    let root = rule_fixture_root(RULE_ID).join("permission-bounds");
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let output = run_dir(&root, ".no-mistakes.yml", Some(policy), true);
        for finding in output.findings.iter().chain(&output.advisories) {
            let text = std::fs::read_to_string(root.join(&finding.file)).unwrap();
            assert!(
                nth_line(&text, finding.line).contains("uses: actions/checkout"),
                "{finding:?}"
            );
        }
        let raw = run_dir(&root, ".no-mistakes.yml", Some(policy), false);
        assert_eq!(
            raw.findings.len(),
            12 + 2 * usize::from(policy == Unanalyzable::Report)
        );
        assert_eq!(raw.advisories.len(), output.advisories.len());
    }
}

#[test]
fn saved_refs_are_independent_of_credentials_across_policies_and_default_branch() {
    let root = rule_fixture_root(RULE_ID).join("ref-safety");
    for (config_name, configured) in [
        (".no-mistakes.yml", false),
        (".no-mistakes.configured-report.yml", true),
    ] {
        for policy in [
            Unanalyzable::Report,
            Unanalyzable::Advise,
            Unanalyzable::Ignore,
        ] {
            let output = run_dir(&root, config_name, Some(policy), true);
            for finding in output.findings.iter().chain(&output.advisories) {
                let text = std::fs::read_to_string(root.join(&finding.file)).unwrap();
                assert!(
                    nth_line(&text, finding.line).contains("uses: actions/checkout"),
                    "{finding:?}"
                );
            }
            let uncertainty = 27 - 2 * usize::from(configured);
            let raw = run_dir(&root, config_name, Some(policy), false);
            assert_eq!(
                identities(&raw.findings, "checks out a pull-request head ref").len(),
                23
            );
            assert_eq!(
                identities(&raw.findings, "uses actions/checkout while").len(),
                14
            );
            assert_eq!(
                raw.findings.len(),
                37 + (uncertainty + 2) * usize::from(policy == Unanalyzable::Report)
            );
            assert_eq!(
                raw.advisories.len(),
                (uncertainty + 2) * usize::from(policy == Unanalyzable::Advise)
            );
        }
    }
}
