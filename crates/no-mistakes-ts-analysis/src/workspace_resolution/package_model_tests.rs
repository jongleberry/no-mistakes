use super::{IndexedWorkspaceMap, WorkspaceLoadKind, WorkspaceMap, WorkspacePackage};
use serde_json::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn pkg(exports: serde_json::Value, entry: Option<&str>) -> WorkspacePackage {
    WorkspacePackage {
        name: "@synth/self-pkg".to_string(),
        dir: PathBuf::from("/repo"),
        entry: entry.map(PathBuf::from),
        exports: Some(exports),
        imports: None,
    }
}

#[test]
fn root_base_for_load_falls_back_to_export_target_when_entry_is_missing() {
    let expected = Some(PathBuf::from("/repo/dist/index.js"));
    for exports in [
        json!("./dist/index.js"),
        json!({ ".": "./dist/index.js" }),
        json!({ ".": { "types": "./dist/index.d.ts", "default": "./dist/index.js" } }),
        json!({ ".": { "source": "./src/index.ts", "default": "./dist/index.js" } }),
    ] {
        let package = pkg(exports.clone(), None);
        assert_eq!(
            package.root_base_for_load(WorkspaceLoadKind::Import, &[]),
            expected,
            "exports: {exports}"
        );
    }

    let with_source = pkg(
        json!({ ".": { "source": "./src/index.ts", "default": "./dist/index.js" } }),
        None,
    );
    assert_eq!(
        with_source.root_base_for_load(WorkspaceLoadKind::Import, &["source".to_string()]),
        Some(PathBuf::from("/repo/src/index.ts"))
    );
}

#[test]
fn root_base_for_load_keeps_none_for_blocked_or_unexported_root() {
    let blocked = pkg(json!({ ".": null }), None);
    assert_eq!(blocked.root_base_for_load(WorkspaceLoadKind::Import, &[]), None);

    let unexported = pkg(json!({ "./sub": "./dist/sub.js" }), None);
    assert_eq!(unexported.root_base_for_load(WorkspaceLoadKind::Import, &[]), None);
}

#[test]
fn root_base_for_load_preserves_entry_when_present() {
    let package = pkg(
        json!({
            ".": {
                "types": "./dist/index.d.ts",
                "import": "./missing.mjs",
                "require": "./missing.cjs"
            }
        }),
        Some("/repo/src/index.ts"),
    );
    assert_eq!(
        package.root_base_for_load(WorkspaceLoadKind::Import, &[]),
        Some(PathBuf::from("/repo/src/index.ts"))
    );
    assert_eq!(
        package.root_base_for_load(WorkspaceLoadKind::Require, &[]),
        Some(PathBuf::from("/repo/missing.cjs"))
    );
}

#[test]
fn root_package_self_import_resolves_when_emitted_output_is_visible() {
    let root_pkg = pkg(
        json!({ ".": { "types": "./dist/index.d.ts", "default": "./dist/index.js" } }),
        None,
    );
    let map = IndexedWorkspaceMap::new(
        WorkspaceMap::from_packages(Vec::new()).with_root_package(Some(root_pkg)),
        HashSet::new(),
        Default::default(),
    );
    let importer = Path::new("/repo/test/root.test.ts");
    let emitted = PathBuf::from("/repo/dist/index.js");

    let empty = HashSet::new();
    assert_eq!(
        map.resolve_specifier_from_file_visible("@synth/self-pkg", importer, &empty),
        None
    );

    let visible = HashSet::from([emitted.clone()]);
    assert_eq!(
        map.resolve_specifier_from_file_visible("@synth/self-pkg", importer, &visible),
        Some(emitted)
    );
}
