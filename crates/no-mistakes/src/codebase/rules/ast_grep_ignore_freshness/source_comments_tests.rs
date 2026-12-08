use super::source_comments::check_comment_line;
use super::{check_with_files, RULE_ID};
use crate::codebase::ts_source::host_comments_for_path;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/ast-grep-ignore-freshness/fixture")
            .join(name),
    )
}

#[test]
fn host_comment_extractor_covers_ts_markdown_and_rust() {
    let ts_comments = host_comments_for_path(
        "const s = '// ast-grep-ignore: in-string';\n// ast-grep-ignore: real-ts\n/* ast-grep-ignore: block-a\n * ast-grep-ignore: block-b */\n",
        Path::new("src/app.ts"),
    );
    assert_eq!(
        ts_comments,
        vec![
            (2, " ast-grep-ignore: real-ts".to_string()),
            (3, " ast-grep-ignore: block-a".to_string()),
            (4, " * ast-grep-ignore: block-b ".to_string()),
        ]
    );

    let md_comments = host_comments_for_path(
        "```ts\n<!-- ast-grep-ignore: inside-fence -->\n```\n<!-- ast-grep-ignore: real-md -->\n",
        Path::new("docs/notes.md"),
    );
    assert_eq!(md_comments, vec![(4, " ast-grep-ignore: real-md ".to_string())]);

    let rs_comments = host_comments_for_path(
        "let s = \"// ast-grep-ignore: in-str\";\n// ast-grep-ignore: real-rs\n/* ast-grep-ignore: rs-block */\n",
        Path::new("src/lib.rs"),
    );
    let mut direct_findings = Vec::new();
    let known = std::collections::BTreeSet::from(["known-rule".to_string()]);
    check_comment_line(
        "src/app.ts",
        7,
        "ast-grep-ignore: known-rule, stale-rule",
        Some(&known),
        false,
        &mut direct_findings,
    );
    assert_eq!(direct_findings.len(), 1);
    assert_eq!(direct_findings[0].target.as_deref(), Some("stale-rule"));

    let mut broken_findings = Vec::new();
    check_comment_line(
        "src/app.ts",
        10,
        "ast-grep-ignore: stale-rule",
        None,
        true,
        &mut broken_findings,
    );
    check_comment_line(
        "src/app.ts",
        11,
        "ast-grep-ignore:",
        None,
        true,
        &mut broken_findings,
    );
    assert_eq!(broken_findings.len(), 1);
    assert_eq!(broken_findings[0].line, 11);
    assert_eq!(broken_findings[0].target.as_deref(), Some("ast-grep-ignore"));

    let html_comments = host_comments_for_path(
        "<!--\n ast-grep-ignore: multi-a\n ast-grep-ignore: multi-b\n-->\n",
        Path::new("src/view.html"),
    );
    assert_eq!(
        html_comments
            .into_iter()
            .filter(|(_, text)| !text.trim().is_empty())
            .collect::<Vec<_>>(),
        vec![
            (2, " ast-grep-ignore: multi-a".to_string()),
            (3, " ast-grep-ignore: multi-b".to_string()),
        ]
    );

    assert_eq!(
        rs_comments
            .into_iter()
            .filter(|(_, text)| !text.trim().is_empty())
            .collect::<Vec<_>>(),
        vec![
            (2, " ast-grep-ignore: real-rs".to_string()),
            (3, " ast-grep-ignore: rs-block ".to_string()),
        ]
    );
}

#[test]
fn broken_yaml_suppresses_unknown_source_comment_findings_and_invalid_globs_error() {
    let root = fixture_root("tracked");
    let invalid_glob_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(
                "files: [sgconfig.yml]\nsourceInclude: ['[']\n",
            ),
            ..Default::default()
        }],
        ..Default::default()
    };
    let all_files = [
        root.join("sgconfig.yml"),
        root.join("rules/bad.yml"),
        root.join("src/items.ts"),
    ];
    let err = check_with_files(&root, &invalid_glob_config, &all_files).unwrap_err();
    assert!(err.to_string().contains("sourceInclude"), "{err}");

    let broken_yaml_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::codebase::postgres::tests::fixture_rule_options(
                "files: [sgconfig.yml]\nsourceInclude: ['src/**']\n",
            ),
            ..Default::default()
        }],
        ..Default::default()
    };
    let files_with_broken = [
        root.join("sgconfig.yml"),
        root.join("rules/repeated-doc.yml"),
        root.join("src/items.ts"),
    ];
    let findings = check_with_files(&root, &broken_yaml_config, &files_with_broken).unwrap();
    assert!(
        findings.iter().any(|f| f.file == "rules/repeated-doc.yml"),
        "{findings:#?}"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f.file.starts_with("src/") && f.message.contains("unknown rule")),
        "{findings:#?}"
    );
}
