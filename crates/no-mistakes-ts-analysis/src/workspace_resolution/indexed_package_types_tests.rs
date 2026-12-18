use super::{IndexedWorkspaceMap, WorkspaceMap, WorkspacePackage};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn indexed_with_package() -> IndexedWorkspaceMap {
    IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(vec![WorkspacePackage {
            name: "base".to_owned(),
            dir: PathBuf::from("/repo/packages/base"),
            entry: Some(PathBuf::from("/repo/packages/base/index.ts")),
            exports: None,
            imports: None,
        }]),
        std::collections::HashSet::new(),
        BTreeMap::new(),
    )
}

#[test]
fn package_type_overlay_preserves_workspace_package_selection() {
    let workspace = indexed_with_package();
    let overlaid = workspace.with_package_type_overlay(BTreeMap::from([(
        PathBuf::from("/repo/packages/base"),
        Some("module".to_owned()),
    )]));

    assert_eq!(overlaid.packages.len(), 1);
    assert!(overlaid.package_by_name("base").is_some());
    assert_eq!(
        overlaid.package_type_for_file(PathBuf::from("/repo/packages/base/src/query.ts").as_path()),
        Some("module")
    );
}

#[test]
fn nearest_package_type_uses_overlaid_manifest_and_none_shadowing() {
    let workspace = IndexedWorkspaceMap::default().with_package_type_overlay(BTreeMap::from([
        (PathBuf::from("/repo"), Some("commonjs".to_owned())),
        (PathBuf::from("/repo/esm"), Some("module".to_owned())),
        (PathBuf::from("/repo/esm/shadow"), None),
    ]));

    assert_eq!(
        workspace.package_type_for_file(PathBuf::from("/repo/src/query.ts").as_path()),
        Some("commonjs")
    );
    assert_eq!(
        workspace.package_type_for_file(PathBuf::from("/repo/esm/src/query.ts").as_path()),
        Some("module")
    );
    assert_eq!(
        workspace.package_type_for_file(PathBuf::from("/repo/esm/shadow/query.ts").as_path()),
        None
    );
}
