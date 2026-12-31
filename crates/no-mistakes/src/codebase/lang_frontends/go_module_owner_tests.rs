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
