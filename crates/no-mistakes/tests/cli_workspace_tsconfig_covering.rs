use super::cli_workspace_tsconfig::{dependencies, modules, nested_discovery_fixture_root, paths};

#[test]
fn restrictive_single_config_falls_back_for_uncovered_importers() {
    let root = nested_discovery_fixture_root("restrictive-ownership");
    let report = dependencies(&root, "feature/importer.ts", None);

    assert_eq!(paths(&report), vec!["src/value.ts"], "{report:#?}");
    assert!(modules(&report).is_empty(), "{report:#?}");
    assert!(
        report["tsconfig_provenance"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provenance| {
                provenance["importer"] == "feature/importer.ts"
                    && provenance["config"] == "tsconfig.json"
            }),
        "{report:#?}"
    );
}
