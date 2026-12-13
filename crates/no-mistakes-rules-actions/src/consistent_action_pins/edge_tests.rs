use super::*;
use crate::yaml_document::Document;
use std::path::Path;

const SHA_A: &str = "1111111111111111111111111111111111111111";

#[test]
fn parses_version_comments_build_metadata_and_prerelease_order() {
    let v_pre_num = parse::parse_version_comment("# v1.2.0-alpha.2+build.1")
        .unwrap()
        .0;
    let v_pre_num_hi = parse::parse_version_comment("# v1.2.0-alpha.10").unwrap().0;
    let v_pre_text = parse::parse_version_comment("# v1.2.0-alpha.beta")
        .unwrap()
        .0;
    let v_release = parse::parse_version_comment("# v1.2").unwrap().0;
    assert!(v_pre_num < v_pre_num_hi);
    assert!(v_pre_num_hi < v_pre_text);
    assert!(v_pre_text < v_release);
    assert_eq!(
        v_release,
        parse::parse_version_comment("# v1.2.0").unwrap().0
    );
    for invalid in ["#", "#   ", "# v1+", "# v1+bad meta", "# v1-", "# v1-bad!"] {
        assert_eq!(parse::parse_version_comment(invalid), None, "{invalid}");
    }
}

#[test]
fn collects_recovery_document_and_reports_alias_budget_overflow() {
    let yaml = format!("jobs:\n  a:\n    steps:\n      - uses: actions/setup-node@{SHA_A} # v4\n");
    let recovery = Document::parse_with_scalars(&yaml).unwrap();
    let empty = Document::empty();
    let collected = collect_parsed_yaml(ParsedYamlInput {
        path: Path::new(".github/workflows/ci.yml"),
        root: Path::new("."),
        file: ".github/workflows/ci.yml",
        doc: &empty,
        incomplete_line: Some(1),
        recovery: Some(&recovery),
        content: &yaml,
    });
    assert_eq!(collected.pins.len(), 1);
    assert_eq!(collected.findings.len(), 1);
    assert_eq!(
        collected.findings[0].target.as_deref(),
        Some("unanalyzable")
    );

    let bomb = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/alias-budget/.github/workflows/ci.yml"
    ));
    let (doc, incomplete_line) = Document::parse_with_comments(bomb);
    let over = collect_parsed_yaml(ParsedYamlInput {
        path: Path::new(".github/workflows/bomb.yml"),
        root: Path::new("."),
        file: ".github/workflows/bomb.yml",
        doc: &doc,
        incomplete_line,
        recovery: None,
        content: bomb,
    });
    assert!(over
        .findings
        .iter()
        .any(|f| f.message.contains("exceeded its budget")));
}
