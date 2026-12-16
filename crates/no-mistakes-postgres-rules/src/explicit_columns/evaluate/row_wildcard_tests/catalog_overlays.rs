use super::super::evaluate_statement_file;
use super::super::tests::{compile, fixture, load_catalog, FsSources};
use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn row_wildcard_catalog_overlays_and_opaque_inputs() {
    let fixture_dir = fixture("parenthesized-row-wildcards");
    let catalog = load_catalog(&fixture_dir);
    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: fail\n");

    let empty_cat = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"empty":{"columns":{}}}}"#,
    )
    .unwrap();
    for (sql, cat) in [
        (
            "SELECT (id).* FROM widgets AS w(id, label, extra);",
            &catalog,
        ),
        ("SELECT (x).* FROM empty AS e(x);", &empty_cat),
    ] {
        let mut stmt = extract_sql_statement_facts(sql);
        stmt.path = fixture_dir.join("sql").join("invalid-alias-overlay.sql");
        let eval = evaluate_statement_file(&fixture_dir, &stmt, true, &opts, cat, &FsSources);
        assert_eq!(
            eval.findings[0].finding.target.as_deref(),
            Some("unanalyzable"),
            "{sql}"
        );
    }

    let mut cte_unknown = extract_sql_statement_facts(
        "WITH c AS (SELECT 1) SELECT (c).* FROM uncataloged CROSS JOIN c;",
    );
    cte_unknown.path = fixture_dir.join("sql").join("cte-unknown.sql");
    assert_eq!(
        evaluate_statement_file(
            &fixture_dir,
            &cte_unknown,
            true,
            &opts,
            &catalog,
            &FsSources
        )
        .findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );

    let mut view_stmt = extract_sql_statement_facts("SELECT (payload).* FROM contact_envelopes;");
    view_stmt.path = fixture_dir.join("sql").join("view.sql");
    assert_eq!(
        evaluate_statement_file(&fixture_dir, &view_stmt, true, &opts, &catalog, &FsSources)
            .findings[0]
            .finding
            .target
            .as_deref(),
        Some("widgets")
    );

    let mut derived_clean =
        extract_sql_statement_facts("SELECT (c).* FROM widgets, (SELECT 1 AS a) AS c;");
    derived_clean.path = fixture_dir.join("sql").join("derived-clean.sql");
    assert!(evaluate_statement_file(
        &fixture_dir,
        &derived_clean,
        true,
        &opts,
        &catalog,
        &FsSources
    )
    .findings
    .is_empty());

    let mut cte_opaque =
        extract_sql_statement_facts("WITH c AS (SELECT 1) SELECT (c).* FROM widgets CROSS JOIN c;");
    cte_opaque.path = fixture_dir.join("sql").join("cte-opaque.sql");
    assert_eq!(
        evaluate_statement_file(&fixture_dir, &cte_opaque, true, &opts, &catalog, &FsSources)
            .findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );

    let extra_cat = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"ordering","tables":{"widgets":{"columns":{"id":{"dataType":"uuid","ordinalPosition":1}}},"t_text":{"columns":{"x":{"dataType":"text","ordinalPosition":1}}},"t_wid":{"columns":{"x":{"dataType":"widgets","ordinalPosition":1}}}},"views":{"v_opaque":{}}}"#,
    )
    .unwrap();
    for sql in [
        "SELECT (x).* FROM t_text, t_wid;",
        "SELECT (x).* FROM v_opaque;",
    ] {
        let mut s = extract_sql_statement_facts(sql);
        s.path = fixture_dir.join("sql").join("extra.sql");
        assert_eq!(
            evaluate_statement_file(&fixture_dir, &s, true, &opts, &extra_cat, &FsSources).findings
                [0]
            .finding
            .target
            .as_deref(),
            Some("unanalyzable")
        );
    }

    let mut view_alias_stmt = extract_sql_statement_facts(
        "SELECT (payload).* FROM contact_envelopes AS e(renamed_address);",
    );
    view_alias_stmt.path = fixture_dir.join("sql").join("view-alias.sql");
    assert_eq!(
        evaluate_statement_file(
            &fixture_dir,
            &view_alias_stmt,
            true,
            &opts,
            &catalog,
            &FsSources
        )
        .findings[0]
            .finding
            .target
            .as_deref(),
        Some("widgets")
    );

    let no_inventory_cat = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"opaque_inventory":{"columns":null}}}"#,
    )
    .unwrap();
    let mut no_inventory_stmt =
        extract_sql_statement_facts("SELECT (payload).* FROM opaque_inventory AS e(id);");
    no_inventory_stmt.path = fixture_dir.join("sql").join("no-inventory.sql");
    assert_eq!(
        evaluate_statement_file(
            &fixture_dir,
            &no_inventory_stmt,
            true,
            &opts,
            &no_inventory_cat,
            &FsSources,
        )
        .findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );

    let mut overlong_values =
        extract_sql_statement_facts("SELECT (d).* FROM (VALUES (1)) AS d(n, extra);");
    overlong_values.path = fixture_dir.join("sql").join("overlong-values.sql");
    assert_eq!(
        evaluate_statement_file(
            &fixture_dir,
            &overlong_values,
            true,
            &opts,
            &catalog,
            &FsSources
        )
        .findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );
}
