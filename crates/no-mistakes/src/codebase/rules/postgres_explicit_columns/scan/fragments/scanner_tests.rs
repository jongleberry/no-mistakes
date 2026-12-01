use super::{compile_options, test_catalog, test_options, CheckFactMap, Options};
use super::super::scan_embedded_fragments;

#[test]
fn scan_fragments_respects_returning_option_cte_vs_target_and_per_occurrence_dedup() {
    use crate::codebase::postgres::embedded::{
        extract_embedded_sql_from_source, CallSqlFragment, EmbeddedSqlOptions,
    };
    use crate::codebase::rules::PostgresFindings;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::path::Path;
    use std::sync::Arc;

    let catalog = test_catalog();
    let facts = CheckFactMap::default();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let mut file = extract_embedded_sql_from_source(
        Path::new("/repo/src/a.ts"),
        "",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    let mk = |sql: &str, line, span, ctx: Option<&str>, append_site| CallSqlFragment {
        sql: sql.to_string(),
        line,
        span,
        context_sql: ctx.map(str::to_string),
        append_site,
        deferred_append: false,
        assembly: Default::default(),
        source_origins: Default::default(),
        preceding_tokens: None,
        append_owner: None,
    };
    file.call_spans = vec![(0, 10), (11, 20), (21, 30), (31, 40), (41, 50), (51, 60)];
    for (span, frag) in [
        (
            (51, 60),
            mk(
                "SELECT * FROM wide; UPDATE wide SET id = 1 RETURNING *",
                5,
                (51, 60),
                None,
                None,
            ),
        ),
        (
            (41, 50),
            mk("wide SET a = 1 RETURNING *", 3, (41, 50), Some("UPDATE "), None),
        ),
        (
            (0, 10),
            mk(
                "RETURNING *",
                1,
                (0, 10),
                Some("WITH wide AS (SELECT 1) UPDATE wide SET a = 1"),
                None,
            ),
        ),
        (
            (11, 20),
            mk("SELECT row_to_json(w.*) FROM wide w", 1, (11, 20), None, None),
        ),
        (
            (21, 30),
            mk("SELECT * FROM unknown_tbl", 1, (21, 30), None, None),
        ),
        (
            (31, 40),
            mk("SELECT q.*", 2, (31, 40), Some("SELECT 1 FROM (SELECT 1) AS q"), None),
        ),
    ] {
        file.call_fragments.insert(span, vec![frag]);
    }

    let mut findings = PostgresFindings::default();
    scan_embedded_fragments(
        Path::new("/repo"),
        &test_options(),
        &[&file],
        &catalog,
        &sources,
        &facts,
        &mut findings,
    );
    assert_eq!(findings.0.len(), 4);
    assert_eq!(facts.sql_verdicts().len(), 1);

    let no_ret = compile_options(&Options {
        import_specifier: "@example/db".to_string(),
        schema_catalog_path: "db/schema.json".to_string(),
        relations: vec!["wide".to_string()],
        check_returning: Some(false),
        ..Default::default()
    })
    .unwrap();
    let mut findings2 = PostgresFindings::default();
    scan_embedded_fragments(
        Path::new("/repo"),
        &no_ret,
        &[&file],
        &catalog,
        &sources,
        &CheckFactMap::default(),
        &mut findings2,
    );
    assert_eq!(findings2.0.len(), 1);

    let mut dedup_file = extract_embedded_sql_from_source(
        Path::new("/repo/src/dedup.ts"),
        r#"import { query } from "@example/db";
import sql from "sql-template-strings";
export function f(flag: boolean) {
  const q = sql`SELECT 1`;
  if (flag) q.append(sql` WHERE id = 1`);
  query(q);
}"#,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    let covered = dedup_file.calls[0]
        .variants
        .iter()
        .flat_map(|v| v.append_sites.iter().copied())
        .next()
        .unwrap();
    dedup_file.call_spans = vec![(0, 5)];
    dedup_file.call_fragments.insert(
        (0, 5),
        vec![
            mk("SELECT * FROM wide", 1, (0, 5), None, None),
            mk("SELECT * FROM wide", 1, (0, 5), None, None),
            mk("SELECT missing.*", 2, (6, 10), None, None),
            mk("SELECT missing.*", 2, (6, 10), None, None),
        ],
    );
    dedup_file.param_append_fragments = vec![
        mk("SELECT * FROM wide", 3, (20, 30), None, Some(covered)),
        mk("SELECT * FROM wide", 4, (31, 40), None, Some(covered + 999)),
    ];
    let (mut findings3, facts3) = (PostgresFindings::default(), CheckFactMap::default());
    scan_embedded_fragments(
        Path::new("/repo"),
        &test_options(),
        &[&dedup_file],
        &catalog,
        &sources,
        &facts3,
        &mut findings3,
    );
    assert_eq!(findings3.0.len(), 2);
    assert_eq!(facts3.sql_verdicts().len(), 1);
}
