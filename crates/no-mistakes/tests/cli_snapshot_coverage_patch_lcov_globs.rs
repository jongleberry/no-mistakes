use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_lcov_globs_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "lcov-globs-base");
    let patch = rules_path("coverage-patch", "fixture", "lcov-globs-patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    std::fs::rename(root.join(".gitignore.fixture"), root.join(".gitignore")).unwrap();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    std::fs::copy(patch.join("src/math.ts"), root.join("src/math.ts")).unwrap();

    let cases = [
        "glob-merged",
        "hidden-glob",
        "overlap",
        "literal-brackets",
        "shallow-glob",
        "zero-match",
        "empty-glob",
        "invalid-glob",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch_lcov_globs", &cases, &[], &[]);

    for pass_case in ["glob-merged", "hidden-glob", "overlap", "literal-brackets"] {
        assert_eq!(results[pass_case]["exitCode"], 0, "{pass_case}");
        assert!(results[pass_case]["report"]["rules"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    assert_eq!(results["shallow-glob"]["exitCode"], 1);
    let shallow_rules = results["shallow-glob"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(shallow_rules.len(), 1);
    assert_eq!(shallow_rules[0]["target"], "uncovered-lines");
    assert_eq!(
        shallow_rules[0]["uncoveredLines"],
        serde_json::json!([2, 3])
    );

    for incomplete_case in ["zero-match", "empty-glob"] {
        assert_eq!(results[incomplete_case]["exitCode"], 1, "{incomplete_case}");
        assert_eq!(
            results[incomplete_case]["report"]["incomplete"][0]["consumer"],
            "coverage-patch"
        );
    }

    assert_eq!(results["invalid-glob"]["exitCode"], 2);
    assert!(results["invalid-glob"]["stderr"]
        .as_str()
        .unwrap()
        .contains("options.lcovFiles"));
}
