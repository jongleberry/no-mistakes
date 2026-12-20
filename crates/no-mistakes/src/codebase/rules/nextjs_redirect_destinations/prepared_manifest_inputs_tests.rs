use super::{manifest_inputs, nearest_ancestor_package_type};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{FileInventory, SourceStore, VisiblePathSnapshot};
use crate::codebase::workspaces::load_indexed_from_source_store;
use crate::config::v2::load_v2_config;
use std::path::Path;
use std::sync::Arc;

fn load_inputs(
    root: &Path,
    config_name: &str,
) -> (
    Arc<crate::codebase::workspaces::IndexedWorkspaceMap>,
    Arc<crate::codebase::workspaces::IndexedWorkspaceMap>,
) {
    let config_path = root.join(config_name);
    let config = load_v2_config(root, Some(&config_path)).unwrap();
    let snapshot = VisiblePathSnapshot::new(root);
    let sources = snapshot.source_store_for(root);
    let workspace = Arc::new(load_indexed_from_source_store(root, &sources).unwrap_or_default());
    let (_, manifest_workspace) = manifest_inputs(
        root,
        &config,
        Arc::clone(&workspace),
        &sources,
        |path| snapshot.paths_for(path),
    );
    (workspace, manifest_workspace)
}

#[test]
fn sibling_ancestor_overlay_reads_parent_package_type_without_widening_workspace() {
    let fixture = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest-ancestor-format");
    let root = fixture.join("app");
    let (workspace, manifest_workspace) = load_inputs(&root, "sibling-ancestor.yml");

    assert_eq!(
        manifest_workspace.package_type_for_file(&fixture.join("shared/src/esm-ids.ts")),
        Some("module")
    );
    assert_eq!(manifest_workspace.packages.len(), workspace.packages.len());
    assert_eq!(manifest_workspace.packages.len(), 1);
    assert_eq!(manifest_workspace.packages[0].name, "@fixture/sibling-plans");
}

#[test]
fn nested_request_root_overlay_inherits_ancestor_package_type() {
    let fixture = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest-request-ancestor");
    let app = fixture.join("app");
    let (_, manifest_workspace) = load_inputs(&app, "nested-ancestor.yml");

    assert_eq!(
        manifest_workspace.package_type_for_file(&app.join("esm-manifest.ts")),
        Some("module")
    );
    assert_eq!(manifest_workspace.packages.len(), 1);

    let cjs_app = fixture.join("cjs-app");
    let (_, shadow_workspace) = load_inputs(&cjs_app, "nested-shadow.yml");
    assert_eq!(
        shadow_workspace.package_type_for_file(&cjs_app.join("cjs-manifest.ts")),
        None
    );
}

#[test]
fn malformed_ancestor_package_json_shadows_outer_module_type() {
    let root = crate::test_support::fixture_root("workspaces").join("ancestor-malformed-package");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));

    assert_eq!(
        nearest_ancestor_package_type(&root.join("shared/src"), &sources),
        Some((normalize_path(&root.join("shared")), None))
    );
}

#[test]
fn sibling_project_overlay_reads_package_type_inside_sibling_root() {
    let fixture = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest-format");
    let root = fixture.join("app");
    let (workspace, manifest_workspace) = load_inputs(&root, "sibling-esm.yml");

    assert_eq!(
        manifest_workspace.package_type_for_file(&fixture.join("shared/esm-ids.ts")),
        Some("module")
    );
    assert_eq!(manifest_workspace.packages.len(), workspace.packages.len());
}

#[test]
fn manifest_inputs_skips_ancestor_lookup_without_scenario_manifests() {
    let fixture = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest-request-ancestor");
    let app = fixture.join("app");
    let snapshot = VisiblePathSnapshot::new(&app);
    let sources = snapshot.source_store_for(&app);
    let workspace = Arc::new(crate::codebase::workspaces::IndexedWorkspaceMap::default());
    let config = crate::config::v2::NoMistakesConfig::default();
    let reads_before = sources.physical_read_count();

    let (_, result) = manifest_inputs(&app, &config, Arc::clone(&workspace), &sources, |path| {
        snapshot.paths_for(path)
    });

    assert_eq!(sources.physical_read_count(), reads_before);
    assert!(Arc::ptr_eq(&result, &workspace));
}

#[test]
fn ancestor_lookup_stops_at_node_modules_boundary() {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));

    assert_eq!(
        nearest_ancestor_package_type(Path::new("/nonexistent/node_modules/pkg/src"), &sources),
        None
    );
}
