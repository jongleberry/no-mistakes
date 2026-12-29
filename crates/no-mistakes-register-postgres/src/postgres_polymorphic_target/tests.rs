use super::*;
use no_mistakes_core::config::v2::load_v2_config;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-polymorphic-target")
}

#[test]
fn standalone_uses_the_same_saved_migrations_and_options() {
    crate::tests::install_for_test();
    let root = fixture().join("fixture/fail");
    for (name, count) in [
        ("catalog-migrations", 6),
        ("allow", 4),
        ("custom-suffix", 1),
        ("excluded", 0),
        ("off", 0),
    ] {
        let config =
            load_v2_config(&root, Some(&fixture().join(format!("configs/{name}.yml")))).unwrap();
        let files = vec![root.join("schema.sql")];
        assert_eq!(
            check_with_files(&root, &config, &files).unwrap().len(),
            count,
            "{name}"
        );
    }
}

#[test]
fn standalone_validates_options_before_reading_the_catalog() {
    let root = fixture().join("fixture/missing-catalog");
    for (name, expected) in [
        ("missing-path", "schemaCatalogPath: required"),
        ("empty-type-suffix", "typeSuffix: must not be empty"),
        ("empty-id-suffix", "idSuffix: must not be empty"),
        ("same-suffix", "typeSuffix and idSuffix must be different"),
        ("bad-reason", "needs a reason"),
        ("invalid-allow", "table.column"),
        ("duplicate-allow", "duplicate entry"),
        ("unknown-option", "unknown field"),
    ] {
        let path = fixture().join(format!("configs/{name}.yml"));
        let config = serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let error = check_with_files(&root, &config, &[]).unwrap_err();
        assert!(error.to_string().contains(expected), "{name}: {error}");
    }
}
