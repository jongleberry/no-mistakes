use super::super::evaluate_statement_file;
use super::super::tests::{compile, fixture, load_catalog, FsSources};
use crate::explicit_columns::evaluate_fragments;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_locations;
use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, extract_sql_statement_facts};

#[test]
fn fragment_token_fallback_and_row_wildcard_uncertainty_branches() {
    let fixture_dir = fixture("parenthesized-row-wildcards");
    let catalog = load_catalog(&fixture_dir);
    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: fail\n");
    let frag_opts =
        compile("importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 0\n");
    let frag_path = fixture_dir.join("src").join("fragments.ts");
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
        &fixture_dir.join("src").join("branches.ts"),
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
    bad_cast.path = fixture_dir.join("sql").join("bad-cast.sql");
    let bad_cast_eval =
        evaluate_statement_file(&fixture_dir, &bad_cast, true, &opts, &catalog, &FsSources);
    assert_eq!(
        bad_cast_eval.findings[0].finding.target.as_deref(),
        Some("unanalyzable")
    );

    let ignore_opts = compile(
        "importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 0\nunanalyzableSql: ignore\n",
    );
    let mut embedded_unknown = extract_embedded_sql_from_source(
        &fixture_dir.join("src").join("embedded.ts"),
        r#"import { query } from "@example/db"; query("SELECT (make_row()).*");"#,
        &ignore_opts.policy.embedded,
    );
    embedded_unknown.path = fixture_dir.join("src").join("embedded.ts");
    let stmts = embedded_call_facts_with_locations(&embedded_unknown, false, false, true);
    let emb_eval = evaluate_statement_file(
        &fixture_dir,
        &stmts[0],
        false,
        &ignore_opts,
        &catalog,
        &FsSources,
    );
    assert_eq!(emb_eval.advisories.len(), 1);

    let mut ret_unknown = extract_embedded_sql_from_source(
        &fixture_dir.join("src").join("ret_unknown.ts"),
        r#"import { query } from "@example/db"; query("UPDATE widgets SET id = 1 RETURNING (make_row()).*");"#,
        &ignore_opts.policy.embedded,
    );
    ret_unknown.path = fixture_dir.join("src").join("ret_unknown.ts");
    let ret_stmts = embedded_call_facts_with_locations(&ret_unknown, false, false, true);
    let ret_eval = evaluate_statement_file(
        &fixture_dir,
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
    cfg_cast.path = fixture_dir.join("sql").join("cfg-cast.sql");
    let cfg_eval = evaluate_statement_file(
        &fixture_dir,
        &cfg_cast,
        true,
        &cfg_opts,
        &catalog,
        &FsSources,
    );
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
    rt_stmt.path = fixture_dir.join("sql").join("rt.sql");
    assert!(
        evaluate_statement_file(&fixture_dir, &rt_stmt, true, &opts, &rt_cat, &FsSources)
            .findings
            .is_empty()
    );

    let mut rt_alias_stmt =
        extract_sql_statement_facts("SELECT (payload).* FROM rt_envelope AS e(id);");
    rt_alias_stmt.path = fixture_dir.join("sql").join("rt-alias.sql");
    let rt_alias_eval = evaluate_statement_file(
        &fixture_dir,
        &rt_alias_stmt,
        true,
        &opts,
        &rt_cat,
        &FsSources,
    );
    assert_eq!(rt_alias_eval.findings.len(), 1);
    assert_eq!(
        rt_alias_eval.findings[0].finding.target.as_deref(),
        Some("widgets")
    );
}
