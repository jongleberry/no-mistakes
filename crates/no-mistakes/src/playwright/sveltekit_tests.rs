use super::{detect_sveltekit_workspace, DetectedSvelteKitApp, DetectedSvelteKitWorkspace};
use crate::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_playwright::sveltekit::SvelteKitConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn detect_sveltekit_workspace_caches_and_inherits_arc() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/playwright/sveltekit-basics");
    let snapshot = VisiblePathSnapshot::new(&root);
    let first = detect_sveltekit_workspace(&root, &snapshot, None);
    let second = detect_sveltekit_workspace(&root, &snapshot, None);
    assert!(Arc::ptr_eq(&first, &second));

    let child = snapshot.with_request_paths(&root, &snapshot.paths_for(&root));
    child.inherit_sveltekit_workspace_from(&snapshot, &root);
    let inherited = detect_sveltekit_workspace(&root, &child, None);
    assert!(Arc::ptr_eq(&first, &inherited));

    assert_eq!(first.apps.len(), 1);

    let subpkg_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/sveltekit-next-subpackage");
    let subpkg_snapshot = VisiblePathSnapshot::new(&subpkg_root);
    let subpkg = detect_sveltekit_workspace(&subpkg_root, &subpkg_snapshot, None);
    assert!(subpkg.apps.is_empty());
    assert_eq!(
        subpkg
            .app_for_frontend_root(&subpkg_root.join("web"))
            .map(|a| a.package_root),
        None
    );
    assert_eq!(
        subpkg
            .app_for_frontend_root(&subpkg_root.join("web/app"))
            .map(|a| a.package_root),
        None
    );
}

#[test]
fn app_for_frontend_root_uses_nearest_package_without_app_suffix_special_case() {
    let root = PathBuf::from("/repo");
    let web = root.join("web");
    let workspace = DetectedSvelteKitWorkspace {
        apps: vec![DetectedSvelteKitApp {
            package_root: root.clone(),
            config_path: None,
            config: SvelteKitConfig::default(),
            routes_dir: root.join("src/routes"),
            routes_unreadable: false,
        }],
        package_dirs: vec![root.clone(), web.clone()],
    };

    assert!(workspace.app_for_frontend_root(&web).is_none());
    assert!(workspace.app_for_frontend_root(&web.join("app")).is_none());

    let root_app = workspace
        .app_for_frontend_root(&root.join("app"))
        .expect("nearest package is root SvelteKit app even when path ends with /app");
    assert_eq!(root_app.package_root, root);
    assert_eq!(root_app.routes_dir, root.join("app"));
}

#[test]
fn component_route_seeds_respect_nearest_package_when_routes_unreadable() {
    let root = PathBuf::from("/repo");
    let web = root.join("web");
    let root_page = root.join("src/routes/+page.svelte");
    let web_page = web.join("src/routes/+page.svelte");
    let workspace = DetectedSvelteKitWorkspace {
        apps: vec![DetectedSvelteKitApp {
            package_root: root.clone(),
            config_path: None,
            config: SvelteKitConfig::default(),
            routes_dir: root.join("src/routes"),
            routes_unreadable: true,
        }],
        package_dirs: vec![root.clone(), web.clone()],
    };

    let seeds =
        super::component_route_seeds_for_workspace(&[root_page.clone(), web_page], &workspace);
    assert_eq!(seeds, vec![root_page]);
}
