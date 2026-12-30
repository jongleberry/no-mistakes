use super::source_comments::check_comment_line;
use no_mistakes_core::codebase::ts_source::host_comments_for_path;
use std::path::Path;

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
            (
                3,
                " ast-grep-ignore: block-a\n * ast-grep-ignore: block-b ".to_string()
            ),
        ]
    );

    let md_comments = host_comments_for_path(
        "```ts\n<!-- ast-grep-ignore: inside-fence -->\n```\n<!-- ast-grep-ignore: real-md -->\n",
        Path::new("docs/notes.md"),
    );
    assert_eq!(
        md_comments,
        vec![(4, " ast-grep-ignore: real-md ".to_string())]
    );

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
    assert_eq!(
        broken_findings[0].target.as_deref(),
        Some("ast-grep-ignore")
    );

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
        vec![(
            1,
            "\n ast-grep-ignore: multi-a\n ast-grep-ignore: multi-b\n".to_string()
        )]
    );
    assert_eq!(
        find_targets("src/view.html", &html_comments),
        vec![(2, Some("multi-a".into())), (3, Some("multi-b".into()))]
    );

    let py_comments =
        host_comments_for_path("x = 1# ast-grep-ignore: py:stale\n", Path::new("app.py"));
    assert_eq!(
        py_comments,
        vec![(1, " ast-grep-ignore: py:stale".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "echo item#tag # ast-grep-ignore: sh-stale\n",
            Path::new("run.sh")
        ),
        vec![(1, " ast-grep-ignore: sh-stale".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<div><!-- ast-grep-ignore: html-stale --></div>\n",
            Path::new("view.html")
        ),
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
        host_comments_for_path(
            "<textarea\n  rows=\"3\">\n<!-- ast-grep-ignore: inside-multiline -->\n</textarea\n>\n<!-- ast-grep-ignore: after-multiline -->\n",
            Path::new("view.html")
        ),
        vec![(6, " ast-grep-ignore: after-multiline ".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<svg><title><!-- ast-grep-ignore: svg-title-stale --></title></svg>\n",
            Path::new("icon.svg")
        ),
        vec![(1, " ast-grep-ignore: svg-title-stale ".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<root><title><!-- ast-grep-ignore: xml-title-stale --></title></root>\n",
            Path::new("doc.xml")
        ),
        vec![(1, " ast-grep-ignore: xml-title-stale ".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "const html = '<textarea>'; // ast-grep-ignore: after-quoted-tag\n",
            Path::new("view.html")
        ),
        vec![(1, " ast-grep-ignore: after-quoted-tag".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<div title=\"<textarea\nfoo\"><!-- ast-grep-ignore: after-attr-textarea --></div>\n",
            Path::new("view.html")
        ),
        vec![(2, " ast-grep-ignore: after-attr-textarea ".to_string())]
    );
    assert_eq!(
        host_comments_for_path(
            "<svg><script><![CDATA[\n<!-- ast-grep-ignore: in-cdata -->\n]]></script><!-- ast-grep-ignore: after-cdata --></svg>\n",
            Path::new("icon.svg")
        ),
        vec![(3, " ast-grep-ignore: after-cdata ".to_string())]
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
