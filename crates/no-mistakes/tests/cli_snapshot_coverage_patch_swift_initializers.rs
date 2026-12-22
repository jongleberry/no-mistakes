use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

fn commit_only(root: &std::path::Path, patterns: &[&str]) {
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index
        .add_all(patterns, IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
}

#[test]
fn coverage_patch_swift_initializers_json_matches_snapshot() {
    let fixture = rules_path("coverage-patch", "fixture", "swift-initializers");
    let repository = super::saved_fixture::materialize_path(&fixture);
    let root = repository.path();
    // Sources stay untracked, so every line of them is an added line.
    commit_only(root, &["config.yml"]);

    let cases = [(
        "swift-initializers",
        root.to_owned(),
        root.join("config.yml"),
    )];
    assert_saved_fixture_report("coverage_patch_swift_initializers", &cases, &[], &[]);
}

#[test]
fn coverage_patch_empty_reports_json_matches_snapshot() {
    let fixture = rules_path("coverage-patch", "fixture", "empty-reports");
    let repository = super::saved_fixture::materialize_path(&fixture);
    let root = repository.path();
    commit_only(root, &["*"]);

    let failing = [
        "empty-literal",
        "header-only",
        "header-only-glob",
        "missing-literal",
    ];
    let passing = [
        "one-empty-shard",
        "empty-beside-full",
        "disabled",
        "excluded",
        "selects-nothing",
    ];
    let cases: Vec<_> = failing
        .iter()
        .chain(&passing)
        .map(|&case| (case, root.to_owned(), root.join(format!("{case}.yml"))))
        .collect();
    let results = assert_saved_fixture_report("coverage_patch_empty_reports", &cases, &[], &[]);

    for case in failing {
        assert_eq!(results[case]["exitCode"], 1, "{case}");
    }
    for case in passing {
        assert_eq!(results[case]["exitCode"], 0, "{case}");
    }
}
