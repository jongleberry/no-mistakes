use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "base");
    let patch = rules_path("coverage-patch", "fixture", "patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let config =
        no_mistakes::config::v2::load_v2_config(root, Some(&root.join("strict.yml"))).unwrap();
    let paths = [root.join("src/main.ts")];
    let error =
        no_mistakes::codebase::rules::coverage_patch::check_with_files(root, &config, &paths)
            .unwrap_err();
    assert!(error
        .to_string()
        .contains("open repository for coverage-patch diff scope"));

    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    let clean =
        no_mistakes::codebase::rules::coverage_patch::check_with_files(root, &config, &paths)
            .unwrap();
    assert!(clean.is_empty());

    for file in ["src/main.ts", "src/no-report.ts", "src/deletion.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let standalone =
        no_mistakes::codebase::rules::coverage_patch::check_with_files(root, &config, &paths)
            .unwrap();
    assert_eq!(standalone.len(), 1);
    assert_eq!(standalone[0].line, 3);
    let non_commit =
        no_mistakes::config::v2::load_v2_config(root, Some(&root.join("non-commit-base.yml")))
            .unwrap();
    let error = no_mistakes::codebase::rules::coverage_patch::check_with_files(
        root,
        &non_commit,
        &[root.join("src/main.ts")],
    )
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<git2::Error>().unwrap().code(),
        git2::ErrorCode::InvalidSpec
    );

    let cases = [
        "strict",
        "deletion",
        "tight-baseline",
        "invalid-exception",
        "duplicate-baseline",
        "malformed-baseline",
        "invalid-utf8",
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
    assert_eq!(
        results["deletion"]["report"]["rules"],
        results["strict"]["report"]["rules"]
    );
    let tight = results["tight-baseline"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(
        tight
            .iter()
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [2, 3]
    );
    assert_eq!(results["invalid-exception"]["exitCode"], 2);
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
    for case in [
        "missing-input",
        "invalid-base",
        "duplicate-baseline",
        "malformed-baseline",
        "invalid-utf8",
    ] {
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
    index
        .remove_path(std::path::Path::new("src/main.ts"))
        .unwrap();
    index.write().unwrap();
    let staged = assert_saved_fixture_report(
        "coverage_patch_staged_deletion",
        &[("staged", root.to_owned(), root.join("strict.yml"))],
        &[],
        &[],
    );
    assert_eq!(staged["staged"], results["strict"]);
    assert_eq!(results["missing"]["exitCode"], 1);
    assert_eq!(
        results["missing"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
}
