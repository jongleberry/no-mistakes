use super::compile;
fn sql_markers(source: &str, marker: &str) -> Vec<(usize, usize)> {
    super::sql_markers(source, marker)
        .into_iter()
        .map(|(line, col, _)| (line, col))
        .collect()
}
fn ts_lines(source: &str, spans: &[(u32, u32)], marker: &str) -> Vec<usize> {
    super::ts_lines(source, spans, marker)
        .into_iter()
        .map(|((line, _), _)| line)
        .collect()
}
use std::path::PathBuf;

fn fixture_sql(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-inventory/fixture")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn compile_validates_marker_and_defaults_window_to_one() {
    assert_eq!(compile(None, None).unwrap(), None);
    assert_eq!(
        compile(Some("  deadlock-safe:".into()), None).unwrap(),
        Some(("deadlock-safe:".into(), 1))
    );
    assert_eq!(
        compile(Some("lock-reason:".into()), Some(0)).unwrap(),
        Some(("lock-reason:".into(), 0))
    );
    assert!(compile(None, Some(1)).is_err());
    assert!(compile(Some("   ".into()), None).is_err());
    assert!(compile(Some("line1\nline2".into()), None).is_err());
    assert!(compile(Some("line1\r".into()), None).is_err());
}

#[test]
fn sql_markers_survive_lexer_errors_and_ignore_string_decoys() {
    let lexer_err = fixture_sql("reason-lexer-error/locks.sql");
    assert_eq!(sql_markers(&lexer_err, "deadlock-safe:"), vec![(1, 4)]);

    let decoy = fixture_sql("reason-marker/locks.sql");
    assert_eq!(sql_markers(&decoy, "deadlock-safe:"), vec![(2, 4), (4, 4)]);

    let stars = fixture_sql("reason-lexer-error/star-marker.sql");
    assert_eq!(
        sql_markers(&stars, "* lock reason:"),
        vec![(1, 4), (4, 4), (8, 2)]
    );
    assert_eq!(sql_markers(&stars, "lock reason:"), vec![(1, 6), (8, 4)]);

    let copy = fixture_sql("reason-lexer-error/copy.sql");
    assert_eq!(sql_markers(&copy, "deadlock-safe:"), vec![(5, 4)]);

    let multi_target =
        "SELECT * FROM jobs j, queues q\nFOR UPDATE /* lock-reason: join locks */ OF j, q;\n";
    assert_eq!(sql_markers(multi_target, "lock-reason:"), vec![(2, 15)]);
}

#[test]
fn ts_lines_handle_line_block_and_tight_closing_comments() {
    let source = concat!(
        "// deadlock-safe: line comment\n",
        "/* deadlock-safe: inline */\n",
        "/* deadlock-safe:*/\n",
        "/*\n",
        " * deadlock-safe: multiline\n",
        " */\n",
    );
    let mut spans = Vec::new();
    for line_start in [
        0usize,
        source.find("/* deadlock-safe: inline").unwrap(),
        source.find("/* deadlock-safe:*/").unwrap(),
        source.find("/*\n").unwrap(),
    ] {
        let rest = &source[line_start..];
        let len = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else {
            rest.find("*/").unwrap() + 2
        };
        spans.push((line_start as u32, (line_start + len) as u32));
    }
    assert_eq!(ts_lines(source, &spans, "deadlock-safe:"), vec![1, 2, 3, 5]);
    assert_eq!(ts_lines(source, &spans, "deadlock-safe:"), vec![1, 2, 3, 5]);
    assert!(ts_lines(source, &spans, "deadlock-safe: missing").is_empty());
    assert_eq!(
        ts_lines("/* lock-reason*/", &[(0, 16)], "lock-reason"),
        vec![1]
    );
}

#[test]
fn category_trims_surrounding_punctuation_and_pipes() {
    let trimmed_order = [
        "category: order.",
        "category: order!",
        "category: order?",
        "category: order:",
        "category: order | other: fn_project",
        "category: order |",
        "category: | order |",
        "category: (order)",
        "category: \"order\"",
        "category: 'order'",
        "category: `order`",
        "category: [order]",
        "category: {order}",
        "category: order - other: fn_project",
    ];
    for text in trimmed_order {
        let lower = text.to_ascii_lowercase();
        assert_eq!(
            super::fields::category(text, &lower),
            Some("order"),
            "{text}"
        );
    }

    for text in ["category: ux.", "category: ux |"] {
        let lower = text.to_ascii_lowercase();
        assert_eq!(super::fields::category(text, &lower), Some("ux"), "{text}");
    }

    for text in ["category: ...", "category: |||"] {
        let lower = text.to_ascii_lowercase();
        assert_eq!(super::fields::category(text, &lower), None, "{text}");
    }

    let rejected = [
        ("category: order-only", Some("order-only")),
        ("category: order | extra note", Some("order | extra note")),
        ("category: order/ux", Some("order/ux")),
        ("category: ux-hint", Some("ux-hint")),
        ("category: _order_", Some("_order_")),
        ("category: @order", Some("@order")),
        ("category: #order", Some("#order")),
    ];
    for (text, expected) in rejected {
        let lower = text.to_ascii_lowercase();
        assert_eq!(super::fields::category(text, &lower), expected, "{text}");
        let sql = format!("-- lock-reason: prevents: race; writer: w; {text}\nSELECT 1;\n");
        let markers = super::sql_markers(&sql, "lock-reason:");
        assert_eq!(markers.len(), 1, "{text}");
        assert_eq!(markers[0].2.category, None, "{text}");
        assert_eq!(markers[0].2.other, None, "{text}");
    }

    let sql = concat!(
        "-- lock-reason: prevents: deadlock; writer: w; category: order | other: fn_project\n",
        "-- lock-reason: prevents: deadlock; writer: w; category: order.\n",
        "-- lock-reason: prevents: wait; writer: w; category: ux.\n",
        "SELECT 1;\n",
    );
    let markers = super::sql_markers(sql, "lock-reason:");
    assert_eq!(markers.len(), 3);
    assert_eq!(markers[0].2.category.as_deref(), Some("order"));
    assert_eq!(markers[0].2.other.as_deref(), Some("fn_project"));
    assert_eq!(markers[1].2.category.as_deref(), Some("order"));
    assert_eq!(markers[1].2.other, None);
    assert_eq!(markers[2].2.category.as_deref(), Some("ux"));
    assert_eq!(markers[2].2.other, None);
}
