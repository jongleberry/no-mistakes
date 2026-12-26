use super::*;
use no_mistakes_ts_facts::extract::ImportKind;

#[test]
fn classify_type_require_and_candidates_combine_types_and_custom_conditions() {
    let root = fixture_root();
    let workspace = reef_workspace(&root);
    let visible: crate::fx::PathSet = fixture_visible(&root).into_iter().collect();
    let loaded = load_tsconfig_with_options(&fixture_path(&root, "tsconfig.json"), None).unwrap();
    let importer = fixture_path(&root, "reader.cts");
    let types = ["types".to_owned()];

    let with_dev = ImportResolver::new(&loaded.config)
        .with_visible(&visible)
        .with_custom_conditions(&loaded.custom_conditions);
    let without_conditions = ImportResolver::new(&loaded.config).with_visible(&visible);

    assert_eq!(
        with_dev
            .classify_type_require("reef/tide-types", &importer, &types, &workspace, &visible)
            .workspace_path(),
        Some(fixture_path(&root, "tide-types.d.ts").as_path())
    );
    assert_eq!(
        without_conditions
            .classify_type_require("reef/tide-types", &importer, &types, &workspace, &visible)
            .workspace_path(),
        None
    );

    let mut seen_extra = Vec::new();
    without_conditions.with_conditions(&types, |conditions| {
        seen_extra.extend_from_slice(conditions);
    });
    assert_eq!(seen_extra, ["types"]);

    let mut visible_no_types = visible;
    visible_no_types.remove(&fixture_path(&root, "tide-types.d.ts"));
    let mut visited_type_req = Vec::new();
    let with_dev_missing = ImportResolver::new(&loaded.config)
        .with_visible(&visible_no_types)
        .with_custom_conditions(&loaded.custom_conditions);
    with_dev_missing.visit_unresolved_candidates(
        "reef/tide-types",
        &importer,
        &workspace,
        &visible_no_types,
        (ImportKind::Require, &types),
        |path| visited_type_req.push(normalize_path(path)),
    );
    assert!(
        visited_type_req.contains(&fixture_path(&root, "tide-types.d.ts")),
        "{visited_type_req:?}"
    );
}
