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

#[test]
fn detect_unreadable_config_requires_routes_and_preserves_read_error() {
    let missing = PathBuf::from("/nonexistent-sveltekit-repo");
    let with_root = VisiblePathSnapshot::from_paths(
        &missing,
        &[PathBuf::from("/"), missing.join("svelte.config.js")],
    );
    let ws = detect_sveltekit_workspace(&missing, &with_root, None);
    assert!(ws.apps.is_empty());

    let with_routes = VisiblePathSnapshot::from_paths(
        &missing,
        &[
            missing.join("svelte.config.js"),
            missing.join("src/routes/+page.svelte"),
        ],
    );
    let ws_routes = detect_sveltekit_workspace(&missing, &with_routes, None);
    assert_eq!(ws_routes.apps.len(), 1);
    let app = &ws_routes.apps[0];
    assert!(app.routes_unreadable);
    assert_eq!(app.config.unreadable_config, Some(1));
    assert!(app
        .config
        .unreadable_reason
        .as_deref()
        .is_some_and(|r| r.contains("failed to read")));
}

#[test]
fn detect_includes_config_with_kit_without_package_json_and_ignores_non_kit_manifest() {
    let cfg_root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/playwright/sveltekit-config"),
    );
    let cfg_snapshot =
        VisiblePathSnapshot::from_paths(&cfg_root, &[cfg_root.join("svelte.config.js")]);
    let cfg_ws = detect_sveltekit_workspace(&cfg_root, &cfg_snapshot, None);
    assert_eq!(cfg_ws.apps.len(), 1);
    assert_eq!(cfg_ws.apps[0].routes_dir, cfg_root.join("src/pages"));
    assert!(!cfg_ws.apps[0].routes_unreadable);

    let web_root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/playwright/sveltekit-next-subpackage/web"),
    );
    let web_snapshot = VisiblePathSnapshot::from_paths(
        &web_root,
        &[
            web_root.join("package.json"),
            web_root.join("src/routes/+page.svelte"),
        ],
    );
    let web_ws = detect_sveltekit_workspace(&web_root, &web_snapshot, None);
    assert!(web_ws.apps.is_empty());
    assert_eq!(web_ws.package_dirs, vec![web_root]);
}

#[test]
fn frontend_root_uses_package_root_when_routes_unreadable_and_dot_when_empty() {
    let root = PathBuf::from("/repo");
    let app = |package_root: PathBuf, routes_dir: PathBuf, routes_unreadable: bool| {
        DetectedSvelteKitApp {
            package_root,
            config_path: None,
            config: SvelteKitConfig::default(),
            routes_dir,
            routes_unreadable,
        }
    };

    assert_eq!(
        app(root.clone(), root.join("src/routes"), false).frontend_root(&root),
        "src/routes"
    );
    assert_eq!(
        app(
            root.join("apps/web"),
            root.join("apps/web/src/routes"),
            true
        )
        .frontend_root(&root),
        "apps/web"
    );
    assert_eq!(
        app(root.clone(), root.join("src/routes"), true).frontend_root(&root),
        "."
    );
    assert_eq!(
        app(root.clone(), root.clone(), false).frontend_root(&root),
        "."
    );
}
