use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "base");
    let patch = rules_path("coverage-patch", "fixture", "patch");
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
    for file in ["src/main.ts", "src/no-report.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let cases = [
        "strict",
        "threshold",
        "baseline",
        "missing",
        "malformed",
        "missing-input",
        "invalid-threshold",
        "unknown-option",
        "invalid-base",
        "outside",
        "empty-base",
        "empty-inputs",
        "outside-input",
        "outside-baseline",
        "message",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch", &cases, &[], &[]);
    let findings = results["strict"]["report"]["rules"].as_array().unwrap();
    assert_eq!(results["strict"]["exitCode"], 1);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "uncovered-lines");
    assert_eq!(results["threshold"]["exitCode"], 0);
    assert_eq!(results["baseline"]["exitCode"], 0);
    assert_eq!(results["outside"]["exitCode"], 0);
    for case in [
        "invalid-threshold",
        "unknown-option",
        "empty-base",
        "empty-inputs",
        "outside-input",
        "outside-baseline",
    ] {
        assert_eq!(results[case]["exitCode"], 2, "{case}: {}", results[case]);
    }
    assert!(results["unknown-option"]["stderr"]
        .as_str()
        .unwrap()
        .contains("bogusOption"));
    for case in ["missing-input", "invalid-base"] {
        assert_eq!(results[case]["exitCode"], 1, "{case}: {}", results[case]);
        assert_eq!(
            results[case]["report"]["incomplete"][0]["consumer"],
            "coverage-patch"
        );
    }
    assert_eq!(
        results["message"]["report"]["rules"][0]["message"],
        "Cover this change."
    );
    assert_eq!(results["malformed"]["exitCode"], 1);
    let malformed = results["malformed"]["report"]["rules"].as_array().unwrap();
    assert!(malformed
        .iter()
        .any(|finding| finding["file"] == "malformed.lcov" && finding["target"] == "unanalyzable"));
    assert_eq!(results["missing"]["exitCode"], 1);
    assert_eq!(
        results["missing"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
}
