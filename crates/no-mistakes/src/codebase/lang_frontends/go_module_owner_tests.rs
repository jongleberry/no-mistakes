use super::GoModuleBoundaries;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
}

fn store_for(paths: &[PathBuf]) -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(paths)))
}

#[test]
fn replace_directive_keeps_nested_module_in_parent_boundary() {
    let root = fixture_dir("go-nested-module-replace");
    let visible = vec![
        root.join("go.mod"),
        root.join("sdk/go.mod"),
        root.join("tools/go.mod"),
    ];
    let sources = store_for(&visible);
    let boundaries = GoModuleBoundaries::from_sources(&root, &[".".into()], &visible, &sources);

    assert!(boundaries.contains(&root.join("sdk/sub/sub.go")));
    assert!(boundaries.contains(&root.join("sdk/go.mod")));
    assert!(!boundaries.contains(&root.join("tools/gen/gen.go")));
    assert!(!boundaries.contains(&root.join("tools/go.mod")));
}

#[test]
fn go_work_use_keeps_nested_module_in_parent_boundary_without_workspace_flag() {
    let root = fixture_dir("go-nested-module-gowork");
    let visible = vec![
        root.join("go.mod"),
        root.join("go.work"),
        root.join("sdk/go.mod"),
        root.join("tools/go.mod"),
    ];
    let sources = store_for(&visible);
    let boundaries = GoModuleBoundaries::from_sources(&root, &[".".into()], &visible, &sources);

    assert!(boundaries.contains(&root.join("sdk/sub/sub.go")));
    assert!(boundaries.contains(&root.join("sdk/go.mod")));
    assert!(!boundaries.contains(&root.join("tools/gen/gen.go")));
    assert!(!boundaries.contains(&root.join("tools/go.mod")));
}

#[test]
fn unreadable_go_work_or_parent_go_mod_stays_conservative() {
    let root = fixture_dir("go-nested-module-replace");
    let visible = vec![root.join("go.mod"), root.join("tools/go.mod")];
    let sources = store_for(&visible);
    let err_work = Err("invalid go.work".to_string());
    let boundaries = GoModuleBoundaries::new(
        &root,
        &[".".into()],
        &visible,
        Some(&sources),
        Some(&err_work),
    );
    assert!(boundaries.contains(&root.join("tools/gen/gen.go")));

    let malformed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/lockfile/gomod/malformed.mod");
    let dir = tempfile::tempdir().unwrap();
    let bad_mod = dir.path().join("go.mod");
    std::fs::copy(malformed, &bad_mod).unwrap();
    let bad_visible = vec![bad_mod, dir.path().join("tools/go.mod")];
    let bad_sources = store_for(&bad_visible);
    let unreadable = GoModuleBoundaries::new(
        dir.path(),
        &[".".into()],
        &bad_visible,
        Some(&bad_sources),
        None,
    );
    assert!(unreadable.contains(&dir.path().join("tools/gen/gen.go")));
}

#[test]
fn unrelated_nested_module_without_parent_replace_or_go_work_stays_excluded() {
    let root = fixture_dir("go-nested-module");
    let visible = vec![
        root.join("go.mod"),
        root.join("go.work"),
        root.join("sdk/go.mod"),
    ];
    let sources = store_for(&visible);
    let boundaries = GoModuleBoundaries::from_sources(&root, &[".".into()], &visible, &sources);

    assert!(!boundaries.contains(&root.join("sdk/sub/sub.go")));
    assert!(!boundaries.contains(&root.join("sdk/go.mod")));
    assert!(boundaries.contains(&root.join("pkg/core/core.go")));
}

#[test]
fn invalid_go_work_in_from_sources_keeps_nested_module_conservative() {
    let root = fixture_dir("go-work-invalid");
    let visible = vec![
        root.join("go.mod"),
        root.join("go.work"),
        root.join("app/go.mod"),
    ];
    let sources = store_for(&visible);
    let boundaries = GoModuleBoundaries::from_sources(&root, &[".".into()], &visible, &sources);

    assert!(boundaries.contains(&root.join("app/cart/cart.go")));
}

#[test]
fn go_work_replace_use_module_replace_and_sibling_replace_keep_fallback() {
    let gw_replace = fixture_dir("go-nested-module-gowork-replace");
    let visible = vec![
        gw_replace.join("go.mod"),
        gw_replace.join("go.work"),
        gw_replace.join("sdk/go.mod"),
        gw_replace.join("tools/go.mod"),
    ];
    let boundaries = GoModuleBoundaries::from_sources(
        &gw_replace,
        &[".".into()],
        &visible,
        &store_for(&visible),
    );
    assert!(boundaries.contains(&gw_replace.join("sdk/sub/sub.go")));
    assert!(!boundaries.contains(&gw_replace.join("tools/gen/gen.go")));

    let use_replace = fixture_dir("go-nested-module-use-replace");
    let visible = vec![
        use_replace.join("go.mod"),
        use_replace.join("go.work"),
        use_replace.join("sdk/go.mod"),
        use_replace.join("tools/go.mod"),
        use_replace.join("other/go.mod"),
    ];
    let boundaries = GoModuleBoundaries::from_sources(
        &use_replace,
        &[".".into()],
        &visible,
        &store_for(&visible),
    );
    assert!(boundaries.contains(&use_replace.join("tools/gen/gen.go")));
    assert!(!boundaries.contains(&use_replace.join("other/misc/misc.go")));

    let sibling = fixture_dir("go-nested-module-sibling-replace");
    let visible = vec![
        sibling.join("a/go.mod"),
        sibling.join("a/sdk/go.mod"),
        sibling.join("a/other/go.mod"),
        sibling.join("b/go.mod"),
    ];
    let boundaries = GoModuleBoundaries::from_sources(
        &sibling,
        &["a".into(), "b".into()],
        &visible,
        &store_for(&visible),
    );
    assert!(boundaries.contains(&sibling.join("a/sdk/sub/sub.go")));
    assert!(!boundaries.contains(&sibling.join("a/other/misc/misc.go")));
}

#[test]
fn owns_normalized_project_keeps_go_work_use_modules_only() {
    let root = fixture_dir("go-nested-module-gowork-no-root-mod");
    let visible = vec![
        root.join("go.work"),
        root.join("app/go.mod"),
        root.join("sdk/go.mod"),
        root.join("tools/go.mod"),
    ];
    let boundaries =
        GoModuleBoundaries::from_sources(&root, &[".".into()], &visible, &store_for(&visible));
    let norm_root = crate::codebase::ts_resolver::normalize_path(&root);
    let sdk_test = norm_root.join("sdk/sub/sub_test.go");
    let tools_test = norm_root.join("tools/gen/gen_test.go");
    assert!(boundaries.owns_normalized_project(
        &sdk_test,
        boundaries.nearest_manifest(&sdk_test),
        &norm_root
    ));
    assert!(!boundaries.owns_normalized_project(
        &tools_test,
        boundaries.nearest_manifest(&tools_test),
        &norm_root
    ));
}

#[test]
fn unreadable_replace_in_go_work_keeps_nested_modules_conservative() {
    let root = fixture_dir("go-nested-module-replace");
    let visible = vec![root.join("go.mod"), root.join("tools/go.mod")];
    let gw = Ok(crate::config::v2::GoWorkFile {
        uses: Default::default(),
        local_replaces: Vec::new(),
        has_unreadable_replace: true,
    });
    let boundaries = GoModuleBoundaries::new(
        &root,
        &[".".into()],
        &visible,
        Some(&store_for(&visible)),
        Some(&gw),
    );
    assert!(boundaries.contains(&root.join("tools/gen/gen.go")));
}
