use super::cli_workspace_tsconfig::{dependencies, modules, nested_discovery_fixture_root, paths};

#[test]
fn restrictive_single_config_does_not_own_uncovered_importers() {
    let root = nested_discovery_fixture_root("restrictive-ownership");
    let report = dependencies(&root, "feature/importer.ts", None);

    assert!(paths(&report).is_empty(), "{report:#?}");
    assert_eq!(modules(&report), vec!["@root/value"], "{report:#?}");
    assert!(
        report["tsconfig_provenance"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provenance| {
                provenance["importer"] == "feature/importer.ts" && provenance["config"].is_null()
            }),
        "{report:#?}"
    );
}
