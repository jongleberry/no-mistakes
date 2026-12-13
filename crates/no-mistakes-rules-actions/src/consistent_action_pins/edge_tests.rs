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

fn pin(file: &str, line: usize, sha: &str, version: Option<&str>, suppressed: bool) -> ActionPin {
    ActionPin {
        action: "actions/setup-node".to_string(),
        sha: sha.to_string(),
        file: file.to_string(),
        line,
        version_comment: version.map(str::to_string),
        suppressed,
    }
}

#[test]
fn excludes_suppressed_pins_before_target_selection_and_handles_all_suppressed() {
    const SHA_B: &str = "2222222222222222222222222222222222222222";
    const SHA_C: &str = "3333333333333333333333333333333333333333";

    let consistent_with_suppressed_v5 = vec![
        pin(".github/workflows/ci.yml", 7, SHA_A, Some("# v4"), false),
        pin(".github/workflows/rel.yml", 7, SHA_A, Some("# v4"), false),
        pin(".github/workflows/canary.yml", 8, SHA_C, Some("# v5"), true),
    ];
    assert!(evaluate_pins(consistent_with_suppressed_v5.clone()).is_empty());
    let deferred = evaluate_pins_with_suppression(consistent_with_suppressed_v5, true);
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].file, ".github/workflows/canary.yml");
    assert!(deferred[0]
        .message
        .contains(&format!("standardize on `{SHA_A}`")));

    let split_with_suppressed_v5 = vec![
        pin(
            ".github/actions/a/action.yml",
            5,
            SHA_A,
            Some("# v3"),
            false,
        ),
        pin(".github/workflows/ci.yml", 7, SHA_B, Some("# v4"), false),
        pin(".github/workflows/canary.yml", 8, SHA_C, Some("# v5"), true),
    ];
    let unsuppressed = evaluate_pins(split_with_suppressed_v5);
    assert_eq!(unsuppressed.len(), 1);
    assert_eq!(unsuppressed[0].file, ".github/actions/a/action.yml");
    assert!(unsuppressed[0]
        .message
        .contains(&format!("standardize on `{SHA_B}`")));
    assert!(!unsuppressed[0].message.contains(SHA_C));

    let all_suppressed_same = vec![
        pin(".github/workflows/a.yml", 5, SHA_A, Some("# v4"), true),
        pin(".github/workflows/b.yml", 5, SHA_A, Some("# v4"), true),
    ];
    assert!(evaluate_pins_with_suppression(all_suppressed_same, true).is_empty());

    let all_suppressed_diff = vec![
        pin(".github/workflows/a.yml", 5, SHA_A, Some("# v3"), true),
        pin(".github/workflows/b.yml", 5, SHA_B, Some("# v4"), true),
    ];
    assert!(evaluate_pins(all_suppressed_diff.clone()).is_empty());
    assert_eq!(
        evaluate_pins_with_suppression(all_suppressed_diff, true).len(),
        2
    );
}
