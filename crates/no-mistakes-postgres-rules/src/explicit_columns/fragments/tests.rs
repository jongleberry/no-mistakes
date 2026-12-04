use super::{evaluate_fragments, SchemaCatalog, StarPolicy};
use no_mistakes_postgres_engine::EmbeddedSqlOptions;

pub(super) fn test_options() -> StarPolicy {
    StarPolicy {
        embedded: EmbeddedSqlOptions::configured("@example/db", &[]),
        max_columns: 2,
        relations: vec!["wide".to_string()],
        whole_row_functions: vec!["row_to_json".to_string()],
        check_returning: true,
    }
}

pub(super) fn test_catalog() -> SchemaCatalog {
    SchemaCatalog::from_json(
        r#"{
            "formatVersion": 2,
            "coverage": "complete",
            "tables": {
                "wide": { "columns": { "id": { "dataType": "uuid" } } },
                "narrow": { "columns": { "id": { "dataType": "uuid" } } }
            },
            "views": {
                "allowed_view": { "columns": { "id": { "dataType": "uuid" } } }
            }
        }"#,
    )
    .unwrap()
}

#[test]
fn scan_fragments_respects_returning_option_cte_vs_target_and_per_occurrence_dedup() {
    use no_mistakes_postgres_engine::embedded::{
        extract_embedded_sql_from_source, CallSqlFragment, EmbeddedSqlOptions,
    };
    use std::path::Path;

    let catalog = test_catalog();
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
            mk(
                "wide SET a = 1 RETURNING *",
                3,
                (41, 50),
                Some("UPDATE "),
                None,
            ),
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
            mk(
                "SELECT row_to_json(w.*) FROM wide w",
                1,
                (11, 20),
                None,
                None,
            ),
        ),
        (
            (21, 30),
            mk("SELECT * FROM unknown_tbl", 1, (21, 30), None, None),
        ),
        (
            (31, 40),
            mk(
                "SELECT q.*",
                2,
                (31, 40),
                Some("SELECT 1 FROM (SELECT 1) AS q"),
                None,
            ),
        ),
    ] {
        file.call_fragments.insert(span, vec![frag]);
    }

    let options = test_options();
    let result = evaluate_fragments(&file, "src/a.ts", None, &options, &catalog);
    assert_eq!(result.findings.len(), 4);
    assert_eq!(result.advisories.len(), 1);

    let no_returning = StarPolicy {
        check_returning: false,
        ..test_options()
    };
    let result = evaluate_fragments(&file, "src/a.ts", None, &no_returning, &catalog);
    assert_eq!(result.findings.len(), 1);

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
    let result = evaluate_fragments(&dedup_file, "src/dedup.ts", None, &options, &catalog);
    assert_eq!(result.findings.len(), 2);
    assert_eq!(result.advisories.len(), 1);
}
