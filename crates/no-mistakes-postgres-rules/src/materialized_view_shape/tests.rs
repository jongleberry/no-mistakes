use super::{compile, evaluate, usable, BaseTable, Options, RULE_ID};
use no_mistakes_postgres_engine::{AllowEntry, CatalogIndexInfo, SchemaCatalog};
use std::path::PathBuf;

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-materialized-view-shape/fixture")
        .join(scenario)
}

fn index_info(valid: bool, ready: bool, live: bool) -> CatalogIndexInfo {
    CatalogIndexInfo {
        state_unobserved: false,
        migration_lookup_proof: false,
        static_uniqueness: false,
        name: "idx_test".to_string(),
        access_method: "btree".to_string(),
        unique: true,
        primary: false,
        constraint_backed: false,
        attached_partition: None,
        valid,
        ready,
        live,
        immediate: true,
        predicate: None,
        predicate_terms: None,
        keys: Vec::new(),
        definition: String::new(),
    }
}

#[test]
fn usable_requires_valid_ready_and_live_index_flags() {
    assert!(usable(&index_info(true, true, true)));
    assert!(!usable(&index_info(false, true, true)));
    assert!(!usable(&index_info(true, false, true)));
    assert!(!usable(&index_info(true, true, false)));
}

#[test]
fn compile_validates_catalog_path_base_tables_window_functions_and_allows() {
    let valid = Options {
        schema_catalog_path: "schema.json".to_string(),
        sql_include: Vec::new(),
        min_additional_indexes: Some(2),
        window_functions: vec!["fn_min_uuidv7".into(), "public.fn_floor".into()],
        allow_base_tables: vec![BaseTable {
            table: "countries".to_string(),
            reason: "catalogue-sized".to_string(),
        }],
        allow: vec![AllowEntry {
            object: "materialized-view:legacy_mv".to_string(),
            reason: "reviewed".to_string(),
        }],
    };
    let compiled = compile(&valid).unwrap();
    assert_eq!(compiled.path, "schema.json");
    assert_eq!(compiled.additional, 2);
    assert_eq!(compiled.functions.len(), 2);
    assert_eq!(compiled.base_tables.len(), 1);

    assert!(compile(&Options::default()).is_ok());

    let mut blank_table = valid.clone();
    blank_table.allow_base_tables[0].table = " ".to_string();
    assert!(compile(&blank_table)
        .err()
        .unwrap()
        .to_string()
        .contains("allowBaseTables"));

    let mut blank_reason = valid.clone();
    blank_reason.allow_base_tables[0].reason = " ".to_string();
    assert!(compile(&blank_reason)
        .err()
        .unwrap()
        .to_string()
        .contains("allowBaseTables"));

    let mut dup_table = valid.clone();
    dup_table.allow_base_tables.push(BaseTable {
        table: "countries".to_string(),
        reason: "second".to_string(),
    });
    assert!(compile(&dup_table)
        .err()
        .unwrap()
        .to_string()
        .contains("duplicate table countries"));

    let mut blank_window = valid.clone();
    blank_window.window_functions = vec![" ".to_string()];
    assert!(compile(&blank_window)
        .err()
        .unwrap()
        .to_string()
        .contains("windowFunctions: names must not be empty"));

    let mut bad_window = valid.clone();
    bad_window.window_functions = vec!["fn_floor()".to_string()];
    assert!(compile(&bad_window)
        .err()
        .unwrap()
        .to_string()
        .contains("expected a PostgreSQL function name, found fn_floor()"));
}

#[test]
fn evaluate_applies_custom_message_prefix_and_preserves_rule_id() {
    let options = Options {
        schema_catalog_path: "schema.json".to_string(),
        sql_include: Vec::new(),
        min_additional_indexes: None,
        window_functions: vec!["fn_min_uuidv7".to_string()],
        allow_base_tables: vec![BaseTable {
            table: "countries".to_string(),
            reason: "catalogue-sized".to_string(),
        }],
        allow: Vec::new(),
    };
    let compiled = compile(&options).unwrap();
    let raw =
        std::fs::read_to_string(fixture_dir("legacy-index-data").join("schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&raw).unwrap();
    let findings = evaluate(&compiled, &catalog, Some("MV policy:"));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, RULE_ID);
    assert!(findings[0].target.is_none());
    assert!(findings[0].message.starts_with("MV policy: schema.json:"));
}
