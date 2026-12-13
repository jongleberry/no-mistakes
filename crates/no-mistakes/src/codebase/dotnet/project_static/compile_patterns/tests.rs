use super::*;

#[test]
fn case_variants_follow_host_matching_and_keep_inventory_spelling() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/compile-patterns/checks");
    let input = std::fs::read_to_string(root.join("Checks.csproj")).unwrap();
    let doc = roxmltree::Document::parse(&input).unwrap();
    let pattern = doc
        .descendants()
        .filter_map(|item| item.attribute("Include"))
        .next_back()
        .unwrap();
    let file = resolve_msbuild_path(&root, "Specs/sub/case2.cs");
    assert!(file.is_file());
    let files = [file];
    let path = resolve_msbuild_path(&root, pattern);
    assert!(matches(path.clone(), &files, false).is_empty());
    assert_eq!(matches(path, &files, true), files);
}
