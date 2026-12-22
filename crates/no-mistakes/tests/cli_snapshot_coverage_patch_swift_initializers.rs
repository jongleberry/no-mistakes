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
    let unchanged = super::saved_fixture::materialize_path(&fixture);
    commit_only(unchanged.path(), &["*"]);
    let changed = super::saved_fixture::materialize_path(&fixture);
    commit_only(changed.path(), &["*"]);
    std::fs::copy(
        fixture.join("patch/src/math.ts"),
        changed.path().join("src/math.ts"),
    )
    .unwrap();

    // Each report shape, its exit code with `requireRecords` off, then on.
    let shapes = [
        ("empty-literal", 0, 1),
        ("header-only", 0, 1),
        ("header-only-glob", 0, 1),
        ("empty-glob", 0, 1),
        ("zero-match", 0, 1),
        ("missing-literal", 0, 1),
        ("one-empty-shard", 0, 0),
        ("empty-beside-full", 0, 0),
        ("disabled", 0, 0),
        ("excluded", 0, 0),
        ("selects-nothing", 0, 0),
    ];
    let mut expected = Vec::new();
    for (shape, off, on) in shapes {
        expected.push((shape.to_owned(), unchanged.path(), shape.to_owned(), off));
        let required = format!("{shape}-required");
        expected.push((required.clone(), unchanged.path(), required, on));
    }
    for config in ["header-only", "header-only-required"] {
        let name = format!("{config}-changed-line");
        expected.push((name, changed.path(), config.to_owned(), 1));
    }
    let not_boolean = "not-boolean".to_owned();
    expected.push((not_boolean.clone(), unchanged.path(), not_boolean, 2));

    let cases: Vec<_> = expected
        .iter()
        .map(|(name, root, config, _)| {
            let config = root.join(format!("{config}.yml"));
            (name.as_str(), root.to_path_buf(), config)
        })
        .collect();
    let results = assert_saved_fixture_report("coverage_patch_empty_reports", &cases, &[], &[]);

    for (name, .., exit_code) in &expected {
        assert_eq!(results[name.as_str()]["exitCode"], *exit_code, "{name}");
    }
}
