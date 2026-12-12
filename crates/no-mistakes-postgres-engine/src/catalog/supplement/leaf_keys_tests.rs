use super::tests::fixture_root;
use super::{supplement_from_file, CatalogTreatment};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn partition_foreign_keys_follow_the_selected_parent() {
    let root = fixture_root();
    let file = "leaf-keys-migration.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
    let migration = SchemaState::from_named_files(&[(file, &facts)]);
    let threads = migration.relation("public", "threads").unwrap();
    assert!(!super::leaf_keys::has_local_key(threads));
    let blue = migration.relation("public", "fabric_blue").unwrap();
    assert!(blue.indexes["blue_pk"].proven);
    assert_eq!(blue.indexes["blue_pk"].attached_partition(), None);
    assert!(!blue.coverage.primary_key_proven());
    let result = supplement_from_file(
        &migration,
        Some("public"),
        &root,
        "leaf-keys-database.json",
        &FsSources,
    )
    .unwrap();
    assert!(result
        .conflicts
        .iter()
        .any(|conflict| conflict.object == "constraint:public.rolls.cloth_dye_fk"));
    assert!(result
        .conflicts
        .iter()
        .any(|conflict| conflict.object == "table:public.silk"
            && conflict.field == "omittedPartitionLeaves"));
    assert!(!result
        .conflicts
        .iter()
        .any(|conflict| conflict.field == "attachedPartition"));
    let deficit = result
        .conflicts
        .iter()
        .find(|conflict| {
            conflict.object == "table:public.yarn" && conflict.field == "omittedPartitionLeaves"
        })
        .unwrap();
    assert_eq!(deficit.migration_value, 2);
    assert_eq!(deficit.catalog_value, 1);
    assert!(!result.conflicts.iter().any(|conflict| matches!(
        conflict.relation.as_str(),
        "public.bundles" | "public.skeins"
    )));
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(sql.table("strips").unwrap().foreign_keys.len(), 2);
    for leaf in ["strips", "rolls"] {
        let keys = &db.table(leaf).unwrap().foreign_keys;
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].columns, ["trim_id"]);
    }
    for leaf in ["cords", "ribbons", "scraps"] {
        let keys = &db.table(leaf).unwrap().foreign_keys;
        assert_eq!(keys.len(), 2, "{leaf}: {keys:?}");
        assert!(keys.iter().any(|key| key.columns == ["dye_id"]));
        assert!(keys.iter().any(|key| key.columns == ["trim_id"]));
    }
    assert_eq!(db.table("bolts").unwrap().foreign_keys.len(), 1);
    let threads = db.table("threads").unwrap();
    assert_eq!(threads.foreign_keys.len(), 1);
    assert_eq!(threads.foreign_keys[0].name, "silk_color_fk");
    let cords = db.table("cords").unwrap();
    assert!(cords
        .foreign_keys
        .iter()
        .any(|key| key.name == "silk_color_fk"));
}
