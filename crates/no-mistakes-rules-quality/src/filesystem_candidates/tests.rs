use super::*;
#[test]
fn classification_normalizes_deduplicates_and_keeps_metadata_rule_context() {
    let root = no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/filesystem-dispatch/forbidden-workspace-project-root/fixture",
        ),
    );
    let package = root.join("fixtures/app/package.json");
    let metadata_context = root.join("packages/domain/package.json");
    let files = vec![
        root.join("fixtures/app/../app/package.json"),
        package.clone(),
    ];
    let metadata = vec![package.clone(), metadata_context.clone()];

    let scope = Scope {
        includes_metadata: true,
        ..Default::default()
    };
    let index = Inventory {
        root: &root,
        files: &files,
        tracked_files: &files,
        metadata_files: &metadata,
        inventory_paths: None,
    }
    .classify(
        Plans::from([
            (scope, vec!["metadata"]),
            (Scope::default(), vec!["source", "same"]),
        ]),
        |_, _| true,
        |_, _| false,
    );
    assert_eq!(index["source"].as_slice(), std::slice::from_ref(&package));
    assert!(Arc::ptr_eq(&index["source"], &index["same"]));
    let candidates = &index["metadata"];
    assert_eq!(
        candidates.iter().filter(|path| *path == &package).count(),
        1
    );
    assert!(candidates.contains(&metadata_context));
    assert!(candidates.windows(2).all(|pair| pair[0] < pair[1]));
}
