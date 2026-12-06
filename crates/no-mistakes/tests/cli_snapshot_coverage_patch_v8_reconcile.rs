use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_v8_reconcile_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "v8-reconcile-base");
    let patch = rules_path("coverage-patch", "fixture", "v8-reconcile-patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    for file in ["page.mts", "untaken.mts", "non-imported.mts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let cases = [
        "page-pass",
        "untaken-fail",
        "non-imported-fail",
        "single-shard-fail",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch_v8_reconcile", &cases, &[], &[]);

    assert_eq!(results["page-pass"]["exitCode"], 0);
    assert!(results["page-pass"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(results["untaken-fail"]["exitCode"], 1);
    assert_eq!(
        results["untaken-fail"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([5, 6])
    );

    assert_eq!(results["non-imported-fail"]["exitCode"], 1);
    assert_eq!(
        results["non-imported-fail"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([5, 6])
    );

    assert_eq!(results["single-shard-fail"]["exitCode"], 1);
    assert_eq!(
        results["single-shard-fail"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([4, 5, 6])
    );
}
