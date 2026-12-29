use super::*;
use std::path::Path;

#[test]
fn prepared_shape_rule_rejects_invalid_discriminant_configuration() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/discriminant-triggers");
    let files = [root.join("schema.json")];
    let sources = super::super::source_store_for_files(&files);
    for (fixture, message) in [
        ("invalid-opt-in.yml", "reportDiscriminantTriggers"),
        ("invalid-column-pattern.yml", "namePattern: invalid regex"),
    ] {
        let config =
            serde_yaml::from_str(&std::fs::read_to_string(root.join(fixture)).unwrap()).unwrap();
        let error = check_with_files_sources_and_facts(
            &root,
            &config,
            &files,
            &sources,
            &no_mistakes_core::codebase::check_facts::CheckFactMap::default(),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }
}
