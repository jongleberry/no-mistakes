use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_invalid_utf8_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "invalid-utf8-base");
    let patch = rules_path("coverage-patch", "fixture", "invalid-utf8-patch");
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
        "comment.ts",
        "Comment.cs",
        "Comment.swift",
        "executable.ts",
        "page.mts",
    ] {
        let file = std::path::Path::new("src").join(file);
        std::fs::copy(patch.join(&file), root.join(&file)).unwrap();
    }

    let pass_cases = [
        "typescript-comment-only",
        "csharp-comment-only",
        "swift-comment-only",
        "typescript-reconciled",
    ];
    let cases: Vec<_> = pass_cases
        .into_iter()
        .chain(["typescript-executable"])
        .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))))
        .collect();
    let results = assert_saved_fixture_report("coverage_patch_invalid_utf8", &cases, &[], &[]);

    for case in pass_cases {
        assert_eq!(results[case]["exitCode"], 0, "{case}");
    }
    // Line 2 is a comment; the first changed line that can run is line 3.
    let rules = &results["typescript-executable"]["report"]["rules"];
    assert_eq!(rules[0]["line"], 3);
}
