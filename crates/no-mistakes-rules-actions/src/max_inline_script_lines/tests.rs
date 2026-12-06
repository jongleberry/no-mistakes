use super::{check_parsed, validate_options, Options};
use crate::script_expressions::gha_kind;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-max-inline-script-lines/fixture")
        .join(name)
}

fn collect_yml(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_yml(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| matches!(ext.to_str(), Some("yml" | "yaml")))
        {
            out.push(path);
        }
    }
}

fn scan_fixture(name: &str, max_lines: usize) -> Vec<RuleFinding> {
    let root = fixture(name);
    let mut paths = Vec::new();
    collect_yml(&root.join(".github"), &mut paths);
    paths.sort();
    let mut findings = Vec::new();
    for path in paths {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let Some(action) = gha_kind(&rel) else {
            continue;
        };
        let source = std::fs::read_to_string(&path).unwrap();
        let value: Value = serde_yaml::from_str(&source).unwrap();
        findings.extend(check_parsed(&rel, &source, &value, action, max_lines));
    }
    findings
}

#[test]
fn validate_options_enforces_positive_limits_and_default() {
    assert_eq!(Options::default().max_lines, 10);
    validate_options(&Options { max_lines: 1 }).unwrap();
    let err = validate_options(&Options { max_lines: 0 }).unwrap_err();
    assert!(err
        .to_string()
        .contains("maxLines must be a positive integer"));
}

#[test]
fn boundary_fixture_reports_workflows_and_composites() {
    let findings: Vec<_> = scan_fixture("boundary", 3)
        .into_iter()
        .filter(|finding| !finding.file.contains("/nested/"))
        .collect();
    assert_eq!(findings.len(), 5, "{findings:?}");
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.file.contains("/actions/"))
            .count(),
        2
    );
}

#[test]
fn scalar_delimiters_and_yaml_comments_do_not_count() {
    for (name, expected) in [("quoted-scalars", 6), ("block-comments", 11)] {
        let findings = scan_fixture(name, 3);
        assert_eq!(findings.len(), expected, "{name}: {findings:?}");
        for finding in findings {
            assert!(finding.message.contains("4 non-blank"), "{finding:?}");
        }
    }
}

#[test]
fn quoted_scalar_comments_preserve_the_following_script_locations() {
    let root = fixture("quoted-scalars");
    let findings = scan_fixture("quoted-scalars", 3);
    let source = std::fs::read_to_string(root.join(".github/workflows/check.yml")).unwrap();
    let expected: Vec<_> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.trim() == "- run: |")
        .map(|(index, _)| index + 1)
        .collect();
    assert_eq!(expected.len(), 2);
    for line in expected {
        assert!(findings.iter().any(|finding| {
            finding.line == line && finding.message.starts_with("Inline script has 4 non-blank")
        }));
    }
}

#[test]
fn flow_step_locations_report_exact_flow_and_block_locations() {
    let root = fixture("flow-locations");
    let findings: Vec<_> = scan_fixture("flow-locations", 3)
        .into_iter()
        .filter(|f| !f.file.contains("file-suppressed"))
        .collect();
    assert!(findings
        .iter()
        .any(|f| f.message.starts_with("Script body")));
    for finding in findings {
        let source = std::fs::read_to_string(root.join(&finding.file)).unwrap();
        let line = source.lines().nth(finding.line - 1).unwrap().trim();
        if finding.message.starts_with("Script body") {
            assert!(line.starts_with("- {"), "{finding:?}: {line}");
        } else {
            assert!(
                line == "- run: |" || line == "run: |",
                "{finding:?}: {line}"
            );
            assert!(finding.message.contains("4 non-blank lines"));
        }
    }
}

#[test]
fn block_action_references_and_anchored_bodies_keep_exact_boundaries() {
    for (name, count) in [("block-uses", 5), ("anchored-scalars", 2)] {
        let root = fixture(name);
        let findings = scan_fixture(name, 3);
        assert_eq!(findings.len(), count, "{name}: {findings:?}");
        for finding in findings {
            assert!(
                finding.message.starts_with("Inline script has 4 non-blank"),
                "{finding:?}"
            );
            let source = std::fs::read_to_string(root.join(&finding.file)).unwrap();
            let line = source.lines().nth(finding.line - 1).unwrap().trim();
            assert!(
                line.starts_with("script:")
                    || line.starts_with("- run:")
                    || line.starts_with("run:"),
                "{finding:?}: {line}"
            );
        }
    }
}

#[test]
fn unsupported_scripts_preserve_other_findings_and_exact_source_locations() {
    let root = fixture("alignment");
    let findings = scan_fixture("alignment", 3);
    let oversized: Vec<_> = findings
        .iter()
        .filter(|f| f.message.starts_with("Inline script"))
        .collect();
    assert_eq!(oversized.len(), 17);
    assert_eq!(findings.len(), 29);
    for finding in oversized {
        let source = std::fs::read_to_string(root.join(&finding.file)).unwrap();
        let line = source.lines().nth(finding.line - 1).unwrap().trim();
        assert!(
            line == "- run: |" || line == "script: |",
            "{}:{}: {line}",
            finding.file,
            finding.line
        );
        assert!(finding.message.contains("4 non-blank lines"));
    }
}
