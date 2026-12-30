use super::super::{collect, Bases};
use super::Index;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn lazy_tokens_skip_unused_files() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        repo_root,
        "test-cases/rules/test-no-skips/python-lazy-tokens",
    );
    let helpers_path = root.join("helpers.py");
    let example_path = root.join("test_example.py");
    let files = vec![helpers_path.clone(), example_path.clone()];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));

    let index = Index::new(&root, &files, &sources, &[]);
    let (helper_source, helper_module) = &index.modules[&helpers_path];
    let (example_source, example_module) = &index.modules[&example_path];
    assert_eq!(
        super::collect(helper_module, helper_source, &index, &helpers_path, false).1,
        0
    );
    assert_eq!(
        super::collect(example_module, example_source, &index, &example_path, false).1,
        0
    );
    assert_eq!(
        super::collect(helper_module, helper_source, &index, &helpers_path, true).1,
        0
    );
    assert_eq!(
        super::collect(example_module, example_source, &index, &example_path, true).1,
        1
    );

    let skip_projection = Bases::new(&root, &files, &sources, &[], false);
    let skip_output = collect(&skip_projection, &example_path, &sources).expect("test_example.py");
    assert!(skip_output.bodies.is_empty());
    assert_eq!(skip_output.skips.len(), 1);

    let body_projection = Bases::new(&root, &files, &sources, &[], true);
    let body_output = collect(&body_projection, &example_path, &sources).expect("test_example.py");
    assert_eq!(body_output.bodies.len(), 2);
    assert_eq!(body_output.skips.len(), 1);
}
