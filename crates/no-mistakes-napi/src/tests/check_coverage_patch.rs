use super::*;

#[test]
fn check_applies_patch_coverage_to_the_same_saved_diff() {
    use no_mistakes::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture");
    let repository = materialize_saved_fixture(&fixtures.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::copy(fixtures.join("patch/src/main.ts"), root.join("src/main.ts")).unwrap();
    let options = json!({ "root": root, "config": root.join("strict.yml") });
    let result: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    let rules = result["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["rule"], "coverage-patch");
    assert_eq!(rules[0]["file"], "src/main.ts");
    assert_eq!(rules[0]["line"], 3);
}
