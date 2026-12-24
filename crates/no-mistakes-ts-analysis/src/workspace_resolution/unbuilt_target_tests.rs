use super::*;
use std::collections::HashSet;

const DIR: &str = "/repo/packages/api";

fn file(name: &str) -> PathBuf {
    Path::new(DIR).join(name)
}

fn package(entry: Option<&str>) -> WorkspacePackage {
    WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from(DIR),
        entry: entry.map(file),
        exports: Some(serde_json::json!({
            ".": {
                "bun": "./dist/bun.js",
                "types": "./dist/index.d.ts",
                "import": "./dist/index.mjs",
                "require": "./dist/index.cjs"
            }
        })),
        imports: None,
    }
}

/// Both workspace maps, so the plain and the indexed lookup stay in step.
fn resolve(
    entry: Option<&str>,
    visible: &[&str],
    load: WorkspaceLoadKind,
    conditions: &[String],
) -> Option<PathBuf> {
    let visible: HashSet<_> = visible.iter().map(|name| file(name)).collect();
    let importer = Path::new("/repo/packages/web/src/main.ts");
    let plain = WorkspaceMap::from_packages(vec![package(entry)]).resolve_from_with_conditions(
        "@x/api",
        importer,
        Some(&visible),
        load,
        conditions,
    );
    let indexed = IndexedWorkspaceMap::from_packages(vec![package(entry)])
        .resolve_with_conditions("@x/api", importer, &visible, load, conditions);
    assert_eq!(plain, indexed);
    plain
}

#[test]
fn an_unbuilt_target_falls_back_to_the_source_entry_for_every_load_kind() {
    let bun = ["bun".to_string()];
    for (load, conditions) in [
        (WorkspaceLoadKind::Import, &[][..]),
        (WorkspaceLoadKind::Require, &[]),
        (WorkspaceLoadKind::Type, &[]),
        (WorkspaceLoadKind::Import, &bun),
    ] {
        assert_eq!(
            resolve(Some("src/index.ts"), &["src/index.ts"], load, conditions),
            Some(file("src/index.ts")),
            "{load:?} {conditions:?}"
        );
        assert_eq!(resolve(None, &[], load, conditions), None, "{load:?}");
    }
}

#[test]
fn a_missing_runtime_target_beside_a_javascript_import_target_stays_unresolved() {
    let resolve = |load, conditions| {
        resolve(
            Some("dist/index.mjs"),
            &["dist/index.mjs"],
            load,
            conditions,
        )
    };
    let import = Some(file("dist/index.mjs"));
    let bun = ["bun".to_string()];

    assert_eq!(resolve(WorkspaceLoadKind::Import, &[]), import);
    assert_eq!(resolve(WorkspaceLoadKind::Require, &[]), None);
    assert_eq!(resolve(WorkspaceLoadKind::Import, &bun), None);
    // Declarations are generated, so the package can still be typed by its entry.
    assert_eq!(resolve(WorkspaceLoadKind::Type, &[]), import);
}

#[test]
fn a_javascript_entry_from_another_manifest_field_is_a_fallback() {
    assert_eq!(
        resolve(
            Some("main.js"),
            &["main.js"],
            WorkspaceLoadKind::Require,
            &[]
        ),
        Some(file("main.js"))
    );
}
