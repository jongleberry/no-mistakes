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
            (3, " ast-grep-ignore: block-a\n * ast-grep-ignore: block-b ".to_string()),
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

    let find_targets = |rel: &str, comments: &[(usize, String)]| {
        let mut out = Vec::new();
        for (line, body) in comments {
            check_comment_line(rel, *line, body, Some(&known), false, &mut out);
        }
        out.into_iter()
            .map(|f| (f.line, f.target))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        find_targets("src/app.ts", &ts_comments),
        vec![
            (2, Some("real-ts".into())),
            (3, Some("block-a".into())),
            (4, Some("block-b".into())),
        ]
    );

    let html_comments = host_comments_for_path(
        "<!--\n ast-grep-ignore: multi-a\n ast-grep-ignore: multi-b\n-->\n",
        Path::new("src/view.html"),
    );
    assert_eq!(
        html_comments,
        vec![(1, "\n ast-grep-ignore: multi-a\n ast-grep-ignore: multi-b\n".to_string())]
    );
    assert_eq!(
        find_targets("src/view.html", &html_comments),
        vec![(2, Some("multi-a".into())), (3, Some("multi-b".into()))]
    );

    let py_comments = host_comments_for_path("x = 1# ast-grep-ignore: py:stale\n", Path::new("app.py"));
    assert_eq!(py_comments, vec![(1, " ast-grep-ignore: py:stale".to_string())]);
    assert_eq!(
        host_comments_for_path("echo item#tag # ast-grep-ignore: sh-stale\n", Path::new("run.sh")),
        vec![(1, " ast-grep-ignore: sh-stale".to_string())]
    );
    assert_eq!(
        host_comments_for_path("<div><!-- ast-grep-ignore: html-stale --></div>\n", Path::new("view.html")),
        vec![(1, " ast-grep-ignore: html-stale ".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<textarea><!-- ast-grep-ignore: retired-rule --></textarea><!-- ast-grep-ignore: real-after -->\n",
            Path::new("view.html")
        ),
        vec![(1, " ast-grep-ignore: real-after ".to_string())]
    );
    assert_eq!(
        find_targets(
            "src/app.ts",
            &[
                (5, " note: ast-grep-ignore: ignored-prose".into()),
                (6, " * ast-grep-ignore: team:rule".into()),
            ]
        ),
        vec![(6, Some("team:rule".into()))]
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
