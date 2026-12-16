mod outer_scopes;

use super::evaluate_statement_file;
use super::tests::{compile, fixture, load_catalog, FsSources};
use crate::explicit_columns::evaluate_fragments;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_locations;
use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, extract_sql_statement_facts};

#[test]
fn fragment_token_fallback_and_row_wildcard_uncertainty_branches() {
    let root = fixture("parenthesized-row-wildcards");
    let catalog = load_catalog(&root);
    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: fail\n");
    let frag_opts =
        compile("importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 0\n");
    let frag_path = root.join("src/fragments.ts");
    let frag_source = std::fs::read_to_string(&frag_path).unwrap();
    let frag_facts =
        extract_embedded_sql_from_source(&frag_path, &frag_source, &frag_opts.policy.embedded);
    let frag_eval = evaluate_fragments(
        &frag_facts,
        "src/fragments.ts",
        Some(&frag_source),
        &frag_opts.policy,
        &catalog,
    );
    assert!(!frag_eval.findings.is_empty());
    assert!(frag_eval.advisories.iter().any(|adv| adv
        .residual_reasons
        .iter()
        .any(|r| r.contains("unknown-row-wildcard"))));

    let source = r#"import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";
export function extraBranches(extra?: SQLStatement) {
  const u = sql`SELECT (address).* FROM contacts AS c WHERE 1 = 1`; if (extra) u.append(extra);
  const e = sql`SELECT (w).* WHERE 1 = 1`; if (extra) e.append(extra);
  const tc = sql`SELECT (w::widgets).* FROM widgets WHERE `; if (extra) tc.append(extra);
  const te = sql`SELECT (make_row()).* FROM widgets WHERE `; if (extra) te.append(extra);
  const ta = sql`SELECT (w).* FROM widgets AS w(w, label) WHERE `; if (extra) ta.append(extra);
  const tf = sql`SELECT (w).* FROM widgets AS w JOIN json_each('{}'::jsonb) AS j ON true WHERE 1 = 1`; if (extra) tf.append(extra);
  const tf2 = sql`SELECT (w).* FROM widgets AS w JOIN unnest(ARRAY[1]) AS j ON true WHERE 1 = 1`; if (extra) tf2.append(extra);
  const cte_ok = sql`WITH seed AS (SELECT 1 AS a) SELECT (seed).* FROM seed WHERE 1 = 1`; if (extra) cte_ok.append(extra);
  const lnb = sql`WITH c AS (SELECT 1 AS a) SELECT (c).* FROM widgets, c WHERE 1 = 1`; if (extra) lnb.append(extra);
  const mr = sql`SELECT missing.* WHERE 1 = 1`; if (extra) mr.append(extra);
  const rw = sql`UPDATE widgets AS w SET name = 'a' RETURNING (w).*`; if (extra) rw.append(extra);
  const rp = sql`WITH seed AS (SELECT id FROM widgets) UPDATE envelopes AS payload SET id = 1 FROM seed RETURNING (payload).*`; if (extra) rp.append(extra);
  return [query(u), query(e), query(tc), query(te), query(ta), query(tf), query(tf2), query(cte_ok), query(lnb), query(mr), query(rw), query(rp)];
}"#;
    let facts = extract_embedded_sql_from_source(
        &root.join("src/branches.ts"),
        source,
        &frag_opts.policy.embedded,
    );
    let eval = evaluate_fragments(
        &facts,
        "src/branches.ts",
        Some(source),
        &frag_opts.policy,
        &catalog,
    );
    assert!(eval.findings.len() >= 2);
    assert!(eval.advisories.iter().any(|adv| adv
        .residual_reasons
        .iter()
        .any(|r| r.contains("unknown-row-wildcard"))));

    let mut bad_cast = extract_sql_statement_facts("SELECT (NULL::unknown_row).* FROM widgets;");
    bad_cast.path = root.join("sql/bad-cast.sql");
    let bad_cast_eval =
        evaluate_statement_file(&root, &bad_cast, true, &opts, &catalog, &FsSources);
    assert_eq!(
        bad_cast_eval.findings[0].finding.target.as_deref(),
        Some("unanalyzable")
    );

    let ignore_opts = compile(
        "importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: ignore\n",
    );
    let mut embedded_unknown = extract_embedded_sql_from_source(
        &root.join("src/embedded.ts"),
        r#"import { query } from "@example/db"; query("SELECT (make_row()).*");"#,
        &ignore_opts.policy.embedded,
    );
    embedded_unknown.path = root.join("src/embedded.ts");
    let stmts = embedded_call_facts_with_locations(&embedded_unknown, false, false, true);
    let emb_eval =
        evaluate_statement_file(&root, &stmts[0], false, &ignore_opts, &catalog, &FsSources);
    assert_eq!(emb_eval.advisories.len(), 1);

    let mut ret_unknown = extract_embedded_sql_from_source(
        &root.join("src/ret_unknown.ts"),
        r#"import { query } from "@example/db"; query("UPDATE widgets SET id = 1 RETURNING (make_row()).*");"#,
        &ignore_opts.policy.embedded,
    );
    ret_unknown.path = root.join("src/ret_unknown.ts");
    let ret_stmts = embedded_call_facts_with_locations(&ret_unknown, false, false, true);
    let ret_eval = evaluate_statement_file(
        &root,
        &ret_stmts[0],
        false,
        &ignore_opts,
        &catalog,
        &FsSources,
    );
    assert_eq!(ret_eval.advisories.len(), 1);

    let cfg_opts = compile("relations: [\"custom_widgets\"]\nmaxColumns: 0\n");
    let mut cfg_cast =
        extract_sql_statement_facts("SELECT (w::custom_widgets).* FROM custom_widgets AS w;");
    cfg_cast.path = root.join("sql/cfg-cast.sql");
    let cfg_eval = evaluate_statement_file(&root, &cfg_cast, true, &cfg_opts, &catalog, &FsSources);
    assert_eq!(
        cfg_eval.findings[0].finding.target.as_deref(),
        Some("custom_widgets")
    );

    let mut rt_cat = catalog.clone();
    let rt_patterns = no_mistakes_postgres_engine::catalog::RuntimeTablePatterns::compile(&[
        no_mistakes_postgres_engine::catalog::RuntimeTableDeclaration {
            pattern: "^rt$".to_string(),
            template: "contacts".to_string(),
        },
        no_mistakes_postgres_engine::catalog::RuntimeTableDeclaration {
            pattern: "^rt_envelope$".to_string(),
            template: "envelopes".to_string(),
        },
    ])
    .unwrap();
    rt_cat.bind_runtime_tables(&rt_patterns);
    let mut rt_stmt = extract_sql_statement_facts("SELECT (address).* FROM rt AS address;");
    rt_stmt.path = root.join("sql/rt.sql");
    assert!(
        evaluate_statement_file(&root, &rt_stmt, true, &opts, &rt_cat, &FsSources)
            .findings
            .is_empty()
    );

    let mut rt_alias_stmt =
        extract_sql_statement_facts("SELECT (payload).* FROM rt_envelope AS e(id);");
    rt_alias_stmt.path = root.join("sql/rt-alias.sql");
    let rt_alias_eval =
        evaluate_statement_file(&root, &rt_alias_stmt, true, &opts, &rt_cat, &FsSources);
    assert_eq!(rt_alias_eval.findings.len(), 1);
    assert_eq!(
        rt_alias_eval.findings[0].finding.target.as_deref(),
        Some("widgets")
    );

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
        stmt.path = root.join("sql/invalid-alias-overlay.sql");
        let eval = evaluate_statement_file(&root, &stmt, true, &opts, cat, &FsSources);
        assert_eq!(
            eval.findings[0].finding.target.as_deref(),
            Some("unanalyzable"),
            "{sql}"
        );
    }

    let mut cte_unknown = extract_sql_statement_facts(
        "WITH c AS (SELECT 1) SELECT (c).* FROM uncataloged CROSS JOIN c;",
    );
    cte_unknown.path = root.join("sql/cte-unknown.sql");
    assert_eq!(
        evaluate_statement_file(&root, &cte_unknown, true, &opts, &catalog, &FsSources).findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );

    let mut view_stmt = extract_sql_statement_facts("SELECT (payload).* FROM contact_envelopes;");
    view_stmt.path = root.join("sql/view.sql");
    assert_eq!(
        evaluate_statement_file(&root, &view_stmt, true, &opts, &catalog, &FsSources).findings[0]
            .finding
            .target
            .as_deref(),
        Some("widgets")
    );

    let mut derived_clean =
        extract_sql_statement_facts("SELECT (c).* FROM widgets, (SELECT 1 AS a) AS c;");
    derived_clean.path = root.join("sql/derived-clean.sql");
    assert!(
        evaluate_statement_file(&root, &derived_clean, true, &opts, &catalog, &FsSources)
            .findings
            .is_empty()
    );

    let mut cte_opaque =
        extract_sql_statement_facts("WITH c AS (SELECT 1) SELECT (c).* FROM widgets CROSS JOIN c;");
    cte_opaque.path = root.join("sql/cte-opaque.sql");
    assert_eq!(
        evaluate_statement_file(&root, &cte_opaque, true, &opts, &catalog, &FsSources).findings[0]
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
        s.path = root.join("sql/extra.sql");
        assert_eq!(
            evaluate_statement_file(&root, &s, true, &opts, &extra_cat, &FsSources).findings[0]
                .finding
                .target
                .as_deref(),
            Some("unanalyzable")
        );
    }

    let mut view_alias_stmt = extract_sql_statement_facts(
        "SELECT (payload).* FROM contact_envelopes AS e(renamed_address);",
    );
    view_alias_stmt.path = root.join("sql/view-alias.sql");
    assert_eq!(
        evaluate_statement_file(&root, &view_alias_stmt, true, &opts, &catalog, &FsSources)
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
    no_inventory_stmt.path = root.join("sql/no-inventory.sql");
    assert_eq!(
        evaluate_statement_file(
            &root,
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
    overlong_values.path = root.join("sql/overlong-values.sql");
    assert_eq!(
        evaluate_statement_file(&root, &overlong_values, true, &opts, &catalog, &FsSources)
            .findings[0]
            .finding
            .target
            .as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn row_wildcard_join_alias_rewrites_stay_conservative() {
    let root = fixture("parenthesized-row-wildcards");
    let catalog = load_catalog(&root);
    let frag_opts =
        compile("importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 0\n");
    let source = r#"import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";
export function joinAliases(extra?: SQLStatement) {
  const joined = sql`SELECT (payload).* FROM (envelopes AS e(envelope_id, payload) CROSS JOIN widgets AS w) AS j(k, renamed_payload), (SELECT 1 AS n) AS payload WHERE true`; if (extra) joined.append(extra);
  const selfJoined = sql`SELECT (payload).* FROM (envelopes AS a(a_id, renamed_payload) CROSS JOIN envelopes AS b) AS j, contacts AS payload WHERE `; if (extra) selfJoined.append(extra);
  return [query(joined), query(selfJoined)];
}"#;
    let facts = extract_embedded_sql_from_source(
        &root.join("src/join-aliases.ts"),
        source,
        &frag_opts.policy.embedded,
    );
    let eval = evaluate_fragments(
        &facts,
        "src/join-aliases.ts",
        Some(source),
        &frag_opts.policy,
        &catalog,
    );
    assert!(eval.findings.is_empty(), "{:#?}", eval.findings);
    assert_eq!(
        eval.advisories
            .iter()
            .filter(|advisory| advisory
                .residual_reasons
                .iter()
                .any(|reason| reason.contains("unknown-row-wildcard")))
            .count(),
        2,
        "{:#?}",
        eval.advisories
    );

    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: fail\n");
    let mut join_renamed = extract_sql_statement_facts(
        "SELECT (payload).* FROM (envelopes AS e(envelope_id, payload) CROSS JOIN widgets AS w) AS j(k, renamed_payload);",
    );
    join_renamed.path = root.join("sql/join-renamed.sql");
    assert_eq!(
        evaluate_statement_file(&root, &join_renamed, true, &opts, &catalog, &FsSources).findings
            [0]
        .finding
        .target
        .as_deref(),
        Some("unanalyzable")
    );
}
