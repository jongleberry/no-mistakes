use super::{recovered_definition, Snapshot};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
use std::collections::BTreeMap;
use std::path::Path;

fn fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/creation-view-reads");
    std::fs::read_to_string(root.join(name)).unwrap()
}

#[test]
fn creation_layout_and_system_calls_must_agree_with_the_export() {
    let schema = extract_migration_facts(&fixture("schema.sql"));
    let controls = extract_migration_facts(&fixture("stale.sql"));
    let state = SchemaState::from_named_files(&[("schema.sql", &schema), ("stale.sql", &controls)]);
    let export: Snapshot = serde_json::from_str(&fixture("schema.json")).unwrap();
    let definitions: BTreeMap<String, String> =
        serde_json::from_str(&fixture("definitions.json")).unwrap();
    let recovers = |name, sql: &str, snapshot: &Snapshot| {
        let relation = state.relation("public", name).unwrap();
        let view = relation.view.as_ref().unwrap();
        recovered_definition(view, relation, sql, snapshot).is_some()
    };
    for name in ["event_rows", "job_rows", "cast_flag", "explicit_flag"] {
        assert!(
            recovers(name, &export.views[name].definition, &export),
            "{name}"
        );
    }
    assert!(recovers(
        "qualified_events",
        &definitions["qualified"],
        &export
    ));
    assert!(recovers(
        "alias_overlap",
        &definitions["alias_overlap"],
        &export
    ));
    for (name, case) in [
        ("event_rows", "comma_sources"),
        ("event_rows", "derived"),
        ("event_rows", "mixed_projection"),
        ("sorted_events", "stale_alias"),
        ("shadowed_class", "shadowed_class"),
        ("event_rows", "extra_filter"),
        ("event_rows", "extra_column"),
        ("event_rows", "wrong_owner"),
        ("event_rows", "reordered"),
        ("event_rows", "wrong_expression"),
        ("event_rows", "ambiguous"),
        ("job_rows", "after_add"),
        ("collision", "collision"),
        ("collision", "system_collision"),
        ("missing_at_creation", "future"),
        ("cast_flag", "stale_routine"),
        ("alias_columns", "qualified"),
    ] {
        assert!(!recovers(name, &definitions[case], &export), "{case}");
    }
    for name in ["real_call", "mixed_calls"] {
        assert!(
            !recovers(name, &export.views["cast_flag"].definition, &export),
            "{name}"
        );
    }
    let mut missing = export.clone();
    missing.search_path_evidence.clear();
    assert!(!recovers(
        "job_rows",
        &export.views["job_rows"].definition,
        &missing
    ));
}

#[test]
fn natural_filters_use_the_unique_owner_at_creation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/natural-filter-reads");
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    let schema = extract_migration_facts(&read("schema.sql"));
    let explicit = extract_migration_facts(&read("views.sql"));
    let namesakes = extract_migration_facts(&read("namesakes.sql"));
    let rows = extract_migration_facts(&read("row-filter.sql"));
    let later = extract_migration_facts(&read("zz-later.sql"));
    let state = SchemaState::from_named_files(&[
        ("schema.sql", &schema),
        ("views.sql", &explicit),
        ("namesakes.sql", &namesakes),
        ("row-filter.sql", &rows),
        ("zz-later.sql", &later),
    ]);
    let export: Snapshot = serde_json::from_str(&read("schema.json")).unwrap();
    let controls: BTreeMap<String, String> = serde_json::from_str(&read("controls.json")).unwrap();
    let recovers = |name, sql: &str| {
        let relation = state.relation("public", name).unwrap();
        recovered_definition(relation.view.as_ref().unwrap(), relation, sql, &export).is_some()
    };
    for name in ["event_rows", "event_details"] {
        assert!(
            recovers(name, &export.views["event_rows"].definition),
            "{name}"
        );
        for case in ["wrong_details", "dropped", "ambiguous"] {
            assert!(!recovers(name, &controls[case]), "{name}: {case}");
        }
    }
    assert!(recovers("owner_rows", &controls["owner"]));
    assert!(!recovers("owner_rows", &controls["wrong_label"]));
    assert!(!recovers("missing", &controls["missing"]));

    let filters: BTreeMap<String, String> = serde_json::from_str(&read("filters.json")).unwrap();
    for name in ["summary", "entry_rows", "entry_payload"] {
        assert!(recovers(name, &filters[name]), "{name}");
    }
    assert!(!recovers("entry_payload", &filters["missing_row"]));

    // An older replay without owner evidence cannot use the current layout.
    let relation = state.relation("public", "owner_rows").unwrap();
    let mut view = relation.view.clone().unwrap();
    view.natural_filter_owners.clear();
    assert!(recovered_definition(&view, relation, &controls["owner"], &export).is_none());
}
