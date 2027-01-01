use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};
use std::path::Path;

fn commit_all(git: &Repository, message: &str) {
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    let parent = git.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    git.commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .unwrap();
}

fn copy_fixture_file(source: &Path, destination: &Path, relative: &str) {
    super::super::saved_fixture::copy_file(source, destination, Path::new(relative));
}

#[test]
fn bun_reexport_repro_matches_snapshot() {
    let saved = rules_path("coverage-patch", "fixture", "bun-reexports/repro");
    let repo = super::super::saved_fixture::materialize_path(&saved.join("base"));
    let root = repo.path();
    let git = Repository::init(root).unwrap();
    commit_all(&git, "base");

    for file in ["backend/index.mts", "backend/branch.mts"] {
        copy_fixture_file(&saved.join("change"), root, file);
    }
    commit_all(&git, "change");

    for file in [
        "uncovered.info",
        "covered.info",
        "default-head.yml",
        "default-worktree.yml",
        "executable-head-miss.yml",
        "executable-head-pass.yml",
        "executable-worktree-miss.yml",
        "invalid-mode.yml",
    ] {
        copy_fixture_file(&saved, root, file);
    }

    let cases = [
        "default-head",
        "default-worktree",
        "executable-head-miss",
        "executable-head-pass",
        "executable-worktree-miss",
        "invalid-mode",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results =
        assert_saved_fixture_report("coverage_patch_bun_reexport_repro", &cases, &[], &[]);

    assert_eq!(results["default-head"]["exitCode"], 0);
    assert_eq!(results["default-worktree"]["exitCode"], 0);
    assert_eq!(results["executable-head-pass"]["exitCode"], 0);
    assert_eq!(results["invalid-mode"]["exitCode"], 2);
    assert!(results["invalid-mode"]["stderr"]
        .as_str()
        .unwrap()
        .contains("options.lcovProviderMode"));

    for miss_case in ["executable-head-miss", "executable-worktree-miss"] {
        assert_eq!(results[miss_case]["exitCode"], 1, "{miss_case}");
        let rules = results[miss_case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{miss_case}");
        assert_eq!(rules[0]["file"], "backend/branch.mts", "{miss_case}");
        assert_eq!(rules[0]["line"], 2, "{miss_case}");
        assert_eq!(
            rules[0]["uncoveredLines"],
            serde_json::json!([2]),
            "{miss_case}"
        );
        assert!(
            rules[0]["message"]
                .as_str()
                .unwrap()
                .contains("0/1 instrumented changed lines"),
            "{miss_case}: {}",
            rules[0]["message"]
        );
    }
}

#[test]
fn bun_reexport_edges_match_snapshot() {
    let saved = rules_path("coverage-patch", "fixture", "bun-reexports/edges");
    let repo = super::super::saved_fixture::materialize_path(&saved.join("base"));
    let root = repo.path();
    let git = Repository::init(root).unwrap();
    commit_all(&git, "base");

    for file in [
        "src/mixed.mts",
        "src/multiline.mts",
        "src/kinds.mts",
        "src/reexport-only.mts",
        "src/crlf.mts",
        "src/unparseable.mts",
        "src/head-reexport.mts",
        "src/head-broken.mts",
        "src/non-bun.mts",
    ] {
        copy_fixture_file(&saved.join("commit"), root, file);
    }
    commit_all(&git, "change");

    for file in ["src/head-reexport.mts", "src/head-broken.mts"] {
        copy_fixture_file(&saved.join("workdir"), root, file);
    }
    for file in [
        "bun.info",
        "v8.info",
        "mixed.yml",
        "multiline.yml",
        "kinds.yml",
        "reexport-only.yml",
        "crlf.yml",
        "unparseable.yml",
        "unparseable-worktree.yml",
        "head-reexport.yml",
        "head-broken.yml",
        "non-bun.yml",
    ] {
        copy_fixture_file(&saved, root, file);
    }

    let cases = [
        "mixed",
        "multiline",
        "kinds",
        "reexport-only",
        "crlf",
        "unparseable",
        "unparseable-worktree",
        "head-reexport",
        "head-broken",
        "non-bun",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results =
        assert_saved_fixture_report("coverage_patch_bun_reexport_edges", &cases, &[], &[]);

    assert_eq!(results["reexport-only"]["exitCode"], 0);
    assert!(results["reexport-only"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(results["mixed"]["exitCode"], 1);
    let mixed = &results["mixed"]["report"]["rules"][0];
    assert_eq!(mixed["uncoveredLines"], serde_json::json!([3]));
    assert!(mixed["message"]
        .as_str()
        .unwrap()
        .contains("1/2 instrumented changed lines"));

    assert_eq!(results["multiline"]["exitCode"], 1);
    assert_eq!(
        results["multiline"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([8])
    );

    assert_eq!(results["kinds"]["exitCode"], 1);
    let kinds = &results["kinds"]["report"]["rules"][0];
    let mut kinds_lines = kinds["uncoveredLines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_u64().unwrap())
        .collect::<Vec<_>>();
    kinds_lines.sort_unstable();
    assert_eq!(kinds_lines, vec![8, 9, 10, 11, 12]);
    // DA:14,1 inside the template literal keeps its hit, so the ratio is 1/6 rather than 0/5.
    assert!(
        kinds["message"]
            .as_str()
            .unwrap()
            .contains("1/6 instrumented changed lines"),
        "{}",
        kinds["message"]
    );

    assert_eq!(results["crlf"]["exitCode"], 1);
    assert_eq!(
        results["crlf"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([3])
    );

    assert_eq!(results["head-reexport"]["exitCode"], 1);
    assert_eq!(
        results["head-reexport"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([3])
    );
    assert!(results["head-reexport"]["report"]["rules"][0]["message"]
        .as_str()
        .unwrap()
        .contains("0/1 instrumented changed lines"));

    for case in ["unparseable", "unparseable-worktree", "head-broken"] {
        assert_eq!(results[case]["exitCode"], 1, "{case}");
        let rules = results[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2, "{case}");
        assert!(
            rules
                .iter()
                .any(|finding| finding["target"] == "unanalyzable"
                    && finding["message"]
                        .as_str()
                        .unwrap()
                        .contains("keeping LCOV counts as reported")),
            "{case}: {rules:?}"
        );
        assert!(
            rules
                .iter()
                .any(|finding| finding["target"] == "uncovered-lines"),
            "{case}: {rules:?}"
        );
    }

    assert_eq!(results["non-bun"]["exitCode"], 1);
    assert_eq!(
        results["non-bun"]["report"]["rules"][0]["uncoveredLines"],
        serde_json::json!([1])
    );
}
