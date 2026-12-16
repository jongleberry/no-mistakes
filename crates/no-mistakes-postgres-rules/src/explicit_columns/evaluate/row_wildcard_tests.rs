mod catalog_overlays;
mod fragment_fallback;
mod outer_scopes;

use super::evaluate_statement_file;
use super::tests::{compile, fixture, load_catalog, FsSources};
use crate::explicit_columns::evaluate_fragments;
use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, extract_sql_statement_facts};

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
