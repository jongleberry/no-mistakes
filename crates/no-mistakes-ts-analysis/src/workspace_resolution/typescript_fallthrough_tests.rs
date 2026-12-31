use super::*;
use std::collections::HashSet;

const DIR: &str = "/repo/packages/api";

fn file(name: &str) -> PathBuf {
    Path::new(DIR).join(name)
}

fn package(exports: serde_json::Value) -> WorkspacePackage {
    WorkspacePackage {
        name: "@x/api".to_string(),
        dir: PathBuf::from(DIR),
        entry: None,
        exports: Some(exports),
        imports: None,
    }
}

fn resolve(
    exports: serde_json::Value,
    visible: &[&str],
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
) -> Option<PathBuf> {
    let visible: HashSet<_> = visible.iter().map(|name| file(name)).collect();
    let importer = Path::new("/repo/packages/web/src/main.ts");
    IndexedWorkspaceMap::from_packages(vec![package(exports)]).typescript_workspace_target(
        "@x/api",
        importer,
        &visible,
        crate::workspace_resolution::TypeScriptLoad {
            kind: load,
            mode,
            conditions: &[],
            runtime: None,
            suffixes: None,
            missing: None,
        },
    )
}

fn types_then_default() -> serde_json::Value {
    serde_json::json!({
        ".": {
            "types": "./dist/index.d.ts",
            "default": "./src/api.ts"
        }
    })
}

#[test]
fn a_missing_types_target_falls_through_to_the_next_condition() {
    assert_eq!(
        resolve(
            types_then_default(),
            &["src/api.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        Some(file("src/api.ts"))
    );
}

#[test]
fn an_existing_types_target_wins_over_later_conditions() {
    assert_eq!(
        resolve(
            types_then_default(),
            &["dist/index.d.ts", "src/api.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        Some(file("dist/index.d.ts"))
    );
}

#[test]
fn a_missing_array_alternative_falls_through_to_the_next_entry() {
    let exports = serde_json::json!({
        ".": [
            "./dist/gone.js",
            { "default": "./src/api.ts" }
        ]
    });
    assert_eq!(
        resolve(
            exports,
            &["src/api.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        Some(file("src/api.ts"))
    );
}

#[test]
fn every_missing_conditional_target_stays_unresolved() {
    assert_eq!(
        resolve(
            types_then_default(),
            &[],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        None
    );
}

#[test]
fn an_extensionless_exports_target_stays_unresolved() {
    let exports = serde_json::json!({
        ".": "./src/feature"
    });
    assert_eq!(
        resolve(
            exports,
            &["src/feature.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        None
    );
}

#[test]
fn a_javascript_exports_target_rewrites_to_typescript_sources() {
    let exports = serde_json::json!({
        ".": "./src/feature.js"
    });
    assert_eq!(
        resolve(
            exports,
            &["src/feature.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        Some(file("src/feature.ts"))
    );
}

#[test]
fn node_conditions_depend_on_the_compiler_mode_and_custom_conditions() {
    use TypeScriptResolutionMode::{Bundler, Node16, NodeNext};
    let matches = |key, mode, custom: &[String]| {
        typescript_condition_matches(key, WorkspaceLoadKind::Import, mode, custom)
    };
    assert!(!matches("node", Bundler, &[]));
    for mode in [Node16, NodeNext] {
        assert!(matches("node", mode, &[]));
    }
    for mode in [Bundler, Node16, NodeNext] {
        for key in ["module-sync", "node-addons"] {
            assert!(!matches(key, mode, &[]));
            assert!(matches(key, mode, &[key.to_owned()]));
        }
    }
}

#[test]
fn unmatched_array_conditions_do_not_hide_a_later_import() {
    let exports = serde_json::json!({
        ".": [{"require": "./require.ts"}, {"import": "./import.ts"}]
    });
    assert_eq!(
        resolve(
            exports,
            &["require.ts", "import.ts"],
            WorkspaceLoadKind::Import,
            TypeScriptResolutionMode::Bundler,
        ),
        Some(file("import.ts"))
    );
}
