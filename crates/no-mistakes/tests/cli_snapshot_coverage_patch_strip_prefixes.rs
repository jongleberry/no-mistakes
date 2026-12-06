use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_strip_prefixes_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "strip-prefixes-base");
    let patch = rules_path("coverage-patch", "fixture", "strip-prefixes-patch");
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
    for file in [
        "dotnet-clients/src/Covered.cs",
        "dotnet-clients/src/Uncovered.cs",
        "dotnet-clients/src/AbsPrefixed.cs",
        "dotnet-clients/src/FileUrlPrefixed.cs",
    ] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let cases = [
        (
            "covered-only",
            root.to_owned(),
            root.join("covered-only.yml"),
        ),
        (
            "all-changed",
            root.to_owned(),
            root.join(".no-mistakes.yml"),
        ),
    ];
    let results = assert_saved_fixture_report("coverage_patch_strip_prefixes", &cases, &[], &[]);

    assert_eq!(results["covered-only"]["exitCode"], 0);
    assert!(results["covered-only"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(results["all-changed"]["exitCode"], 1);
    let rules = results["all-changed"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["target"], "uncovered-lines");
    assert_eq!(rules[0]["file"], "dotnet-clients/src/Uncovered.cs");
    assert_eq!(rules[0]["line"], 3);
    assert_eq!(rules[0]["uncoveredLines"], serde_json::json!([3]));
}
