use super::{catalog_inputs_skipped, options};
use no_mistakes_postgres_engine::catalog::supplement::{supplement_from_value, CatalogTreatment};
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

fn shape(kind: options::Kind) -> options::Shape {
    options::Shape {
        name: "count".into(),
        kind,
        pattern: None,
        exclude: Vec::new(),
    }
}

fn count_catalog(state: &SchemaState, catalog: serde_json::Value) -> SchemaCatalog {
    supplement_from_value(state, Some("public"), catalog)
        .unwrap()
        .project(CatalogTreatment::Skip)
        .unwrap()
}

#[test]
fn skipped_objects_suppress_only_the_count_inputs_they_affect() {
    let sql = "CREATE TYPE job_state AS ENUM ('queued');
        CREATE TABLE job_rows (id bigint, state job_state);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let observed = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "job_rows": {
                "columns": {
                    "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                    "state": { "dataType": "job_state", "nullable": true, "ordinalPosition": 2 }
                },
                "indexes": {}
            }
        },
        "enums": { "job_state": { "values": ["done"] } }
    });
    let enum_skipped = count_catalog(&state, observed.clone());
    assert!(!enum_skipped.skipped().is_empty());
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::TableColumns {
            columns: vec!["state".into()]
        })
    ));
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::TriggerRowLock)
    ));

    let mut missing_column = observed.clone();
    missing_column["tables"]["job_rows"]["columns"]
        .as_object_mut()
        .unwrap()
        .remove("state");
    let column_skipped = count_catalog(&state, missing_column);
    assert!(!catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TableColumns {
            columns: vec!["state".into()]
        })
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::ColumnName {
            pattern: "state".into()
        })
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::Indexes)
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TableIndexCount { above: 1 })
    ));
    assert!(!catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TriggerRowLock)
    ));

    let mut missing_table = observed;
    missing_table["tables"] = serde_json::json!({});
    let table_skipped = count_catalog(&state, missing_table);
    assert!(catalog_inputs_skipped(
        &table_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(catalog_inputs_skipped(
        &table_skipped,
        &shape(options::Kind::TriggerCrossTableWrite)
    ));
}

#[test]
fn parse_key_supports_optional_hash_suffix_and_scoped_paths() {
    use super::sql_counts::parse_key;

    let hashed = parse_key("@scope/pkg/queries.sql:12#3@a1b2c3d4e5f6").unwrap();
    assert_eq!(hashed.file, "@scope/pkg/queries.sql");
    assert_eq!(hashed.line, 12);
    assert_eq!(hashed.position, "@scope/pkg/queries.sql:12#3");
    assert_eq!(hashed.hash, Some("a1b2c3d4e5f6"));

    let plain = parse_key("queries/report.sql:3#2").unwrap();
    assert_eq!(plain.file, "queries/report.sql");
    assert_eq!(plain.line, 3);
    assert_eq!(plain.position, "queries/report.sql:3#2");
    assert_eq!(plain.hash, None);

    assert!(parse_key("queries/report.sql:3#2@").is_none());
    assert!(parse_key("queries/report.sql:3#2@nothex").is_none());
    assert!(parse_key("queries/report.sql:3#").is_none());
}

#[test]
fn positions_matches_hashed_multisets_and_mixed_baselines() {
    use super::file_changes::positions;
    use std::collections::BTreeSet;

    let set = |items: &[&str]| {
        items
            .iter()
            .map(|s| (*s).to_owned())
            .collect::<BTreeSet<_>>()
    };

    // A duplicate of the first statement inserted above another, which moves down.
    let before = set(&["a.sql:1#1@111111111111", "a.sql:3#2@222222222222"]);
    let after = set(&[
        "a.sql:1#1@111111111111",
        "a.sql:3#2@111111111111",
        "a.sql:5#3@222222222222",
    ]);
    let surplus = positions(&after, &before);
    assert_eq!(surplus.added(), "added objects: a.sql:3#2@111111111111");
    assert_eq!(
        surplus.iter().map(String::as_str).collect::<Vec<_>>(),
        ["a.sql:3#2@111111111111"]
    );

    // Mixed file: unhashed entries keep unclear message, but moved hashed entry is dropped.
    let mixed_before = set(&["m.sql:1#1", "m.sql:3#2", "m.sql:5#3@aaaaaaaaaaaa"]);
    let mixed_after = set(&[
        "m.sql:1#1@111111111111",
        "m.sql:3#2@222222222222",
        "m.sql:5#3@333333333333",
        "m.sql:7#4@aaaaaaaaaaaa",
    ]);
    let mixed = positions(&mixed_after, &mixed_before);
    assert_eq!(
        mixed.added(),
        "m.sql rose from 3 to 4 (not in the baseline: m.sql:5#3@333333333333; a new statement can also be at another line, usually just above)"
    );

    // Mixed across files: hashed file is certain, unhashed file stays unclear.
    let cross_before = set(&["h.sql:1#1@111111111111", "u.sql:1#1"]);
    let cross_after = set(&[
        "h.sql:1#1@222222222222",
        "h.sql:3#2@111111111111",
        "u.sql:1#1@333333333333",
        "u.sql:3#2@444444444444",
    ]);
    let cross = positions(&cross_after, &cross_before);
    assert_eq!(
        cross.added(),
        "added objects: h.sql:1#1@222222222222; u.sql rose from 1 to 2 (not in the baseline: u.sql:3#2@444444444444; a new statement can also be at another line, usually just above)"
    );

    // Edited statement left an unmatched baseline hash: rising and falling fall back to unclear.
    let edited_rise_before = set(&["q.sql:1#1@111111111111"]);
    let edited_rise_after = set(&["q.sql:1#1@222222222222", "q.sql:2#2@333333333333"]);
    let edited_rise = positions(&edited_rise_after, &edited_rise_before);
    assert_eq!(
        edited_rise.added(),
        "q.sql rose from 1 to 2 (not in the baseline: q.sql:2#2@333333333333; a new statement can also be at another line, usually just above)"
    );

    let edited_fall_before = set(&["q.sql:1#1@111111111111", "q.sql:2#2@333333333333"]);
    let edited_fall_after = set(&["q.sql:1#1@222222222222"]);
    let edited_fall = positions(&edited_fall_before, &edited_fall_after);
    assert_eq!(
        edited_fall.removed(),
        "q.sql fell from 2 to 1 (only in the baseline: q.sql:2#2@333333333333; a removed statement can also have been at another line, usually just above)"
    );

    // Mixed baseline with identical hashes: exclude only one unmatched position per remaining hash.
    let dup_before = set(&[
        "a.sql:1#1@aaaaaaaaaaaa",
        "a.sql:3#2@aaaaaaaaaaaa",
        "a.sql:5#3",
    ]);
    let dup_after = set(&[
        "a.sql:1#1@111111111111",
        "a.sql:3#2@222222222222",
        "a.sql:5#3@333333333333",
        "a.sql:7#4@aaaaaaaaaaaa",
    ]);
    let dup_mixed = positions(&dup_after, &dup_before);
    assert_eq!(
        dup_mixed.added(),
        "a.sql rose from 3 to 4 (not in the baseline: a.sql:3#2@222222222222; a new statement can also be at another line, usually just above)"
    );
    assert_eq!(dup_mixed.iter().count(), 1);

    // Duplicate position fallback: never emit an empty list.
    let same_pos_before = set(&["a.sql:1#1@111111111111", "a.sql:1#1@222222222222"]);
    let same_pos_after = set(&["a.sql:1#1@333333333333"]);
    let same_pos = positions(&same_pos_before, &same_pos_after);
    assert_eq!(
        same_pos.removed(),
        "a.sql fell from 2 to 1 (only in the baseline: a.sql:1#1@111111111111, a.sql:1#1@222222222222; a removed statement can also have been at another line, usually just above)"
    );
}
