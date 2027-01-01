use super::{is_affected_by_broken_crate, DeclKey, ModKey, RustVisibility};
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::ordinary_workspace;
use no_mistakes_core::codebase::ts_source::VisiblePathSnapshot;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn broken_consumers_only_affect_public_dependency_exports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-workspace-aliases")
        .canonicalize()
        .unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let app = root.join("crates/app");
    let core = root.join("crates/core");
    let workspace = ordinary_workspace(
        &root,
        &snapshot.paths_for(&root),
        &[app.clone(), core.clone()],
        &[],
        &snapshot.source_store_for(&root),
    );
    let key = DeclKey {
        module: ModKey {
            crate_dir: core,
            target: String::new(),
            mod_path: Vec::new(),
        },
        name: "helper".into(),
    };
    let broken = BTreeSet::from([app]);
    let affected = |vis| is_affected_by_broken_crate(&key, &vis, &workspace, &broken);
    assert!(affected(RustVisibility::Public));
    assert!(!affected(RustVisibility::Crate));
}
