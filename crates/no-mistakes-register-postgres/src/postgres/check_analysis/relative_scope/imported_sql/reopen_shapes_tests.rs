//! Saved shapes whose check SQL must stay complete after helper appends.

use super::project;
use super::tests::prepared_in;
use crate::postgres::{EmbeddedSqlKind, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn case_root(rule: &str, name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules")
            .join(rule)
            .join(name),
    )
}

fn project_case(rule: &str, name: &str) -> FileIdMap<CheckFileFacts> {
    let mut files = prepared_in(
        &case_root(rule, name),
        &["ts", "mts"],
        EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    let known = files.keys().cloned().collect::<FxHashSet<_>>();
    project(&mut files, move |specifier, from| {
        let base = from.parent()?.join(specifier);
        for candidate in [
            base.clone(),
            base.with_extension("ts"),
            base.with_extension("mts"),
            base.with_extension("tsx"),
            base.with_extension("js"),
        ] {
            let target = normalize_path(&candidate);
            if known.contains(&target) {
                return Some(target);
            }
        }
        None
    });
    files
}

fn sql_by_file(files: &FileIdMap<CheckFileFacts>) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for (path, file) in files {
        let mut texts = Vec::new();
        for call in &file.postgres().embedded_sql[0].1.calls {
            assert!(!call.is_unanalyzable(), "{path:?} {call:?}");
            if let Some(sql) = &call.sql_text {
                texts.push(sql.clone());
            }
            for variant in &call.variants {
                if !texts.contains(&variant.sql_text) {
                    texts.push(variant.sql_text.clone());
                }
            }
            assert!(
                call.sql_text.is_some() || !call.variants.is_empty(),
                "{path:?} line {}",
                call.line
            );
        }
        if !texts.is_empty() {
            out.insert(
                path.file_name().unwrap().to_string_lossy().into_owned(),
                texts,
            );
        }
    }
    out
}

#[test]
fn cross_module_append_keeps_for_update_parseable() {
    let sql = sql_by_file(&project_case(
        "postgres-lock-ordering",
        "cross-module-claim",
    ));
    let claim = &sql["claim.ts"];
    assert!(claim.iter().any(|sql| {
        sql.contains("failed_id IS NULL")
            && sql.contains("FOR UPDATE OF work")
            && sql.contains("work.id = ANY($1::uuid[])")
            && sql.contains("attempt_count < $2")
            && sql.contains("GREATEST($3::timestamptz, clock_timestamp())")
            && sql.contains("lease_expires_at <= $4")
            && sql.contains("now() + $5 * interval")
            && !sql.contains("sql_placeholder_")
            && !sql.contains("30000")
            && !sql.contains("AND  ORDER")
    }));
    assert!(claim
        .iter()
        .any(|sql| sql == "SELECT work.id FROM work WHERE work.id = ANY($1::uuid[]) ORDER BY work.record_id FOR UPDATE OF work"));
}

#[test]
fn statement_append_keeps_both_arms() {
    let sql = sql_by_file(&project_case("postgres-lock-ordering", "statement-append"));
    let lock = &sql["lock.ts"];
    assert!(lock.iter().any(|sql| {
        sql.contains("placement.a_id = $1")
            && sql.contains(
                "surface.image_id = $2 ORDER BY placement.id LIMIT 1 FOR UPDATE OF placement",
            )
    }));
    assert!(lock.iter().any(|sql| {
        sql.contains("placement.b_id = $1")
            && sql.contains(
                "surface.image_id = $2 ORDER BY placement.id LIMIT 1 FOR UPDATE OF placement",
            )
    }));
    assert!(lock
        .iter()
        .any(|sql| sql == "SELECT placement.id FROM placements placement WHERE placement.id = ANY($1::uuid[]) ORDER BY placement.surface_id FOR UPDATE OF placement"));
}

#[test]
fn plain_string_append_splices_raw_sql() {
    let sql = sql_by_file(&project_case(
        "postgres-required-predicates",
        "raw-column-append",
    ));
    let list = &sql["list.ts"];
    assert!(list.len() >= 2, "{list:?}");
    for text in list {
        assert!(text.contains("s.item_id = c.id"), "{text}");
        assert!(!text.contains("s.item_id = sql_placeholder"), "{text}");
        assert!(text.contains("AND s.visible"), "{text}");
    }
}

#[test]
fn imported_numeric_limit_stays_a_bind() {
    let files = project_case("postgres-conflict-ordering", "imported-limit");
    for (_, file) in &files {
        for call in &file.postgres().embedded_sql[0].1.calls {
            assert_eq!(call.kind, EmbeddedSqlKind::Inline, "{call:?}");
        }
    }
    let insert = &sql_by_file(&files)["insert.ts"];
    assert!(insert.len() >= 2, "{insert:?}");
    for text in insert {
        assert!(text.contains("LIMIT $4"), "{text}");
        assert!(
            text.contains("ON CONFLICT (conversation_id, user_id)"),
            "{text}"
        );
        assert!(!text.contains("100"), "{text}");
        assert!(text.contains("unnest($1::uuid[], $2::text[])"), "{text}");
        assert!(text.contains("SELECT $5, r.user_id, r.role"), "{text}");
        assert!(!text.contains("sql_placeholder_"), "{text}");
    }
    let root_cause = &sql_by_file(&files)["root-cause.ts"];
    assert_eq!(root_cause.len(), 2, "{root_cause:?}");
    for text in root_cause {
        assert!(text.contains("LIMIT $4"), "{text}");
        assert!(text.contains("generate_series(1, $5)"), "{text}");
        assert!(
            text.contains("SELECT $6, i.user_id, i.role FROM input i"),
            "{text}"
        );
        assert!(
            text.contains("ON CONFLICT DO NOTHING RETURNING user_id"),
            "{text}"
        );
        assert!(
            !text.contains("100") && !text.contains("sql_placeholder_"),
            "{text}"
        );
    }
}
