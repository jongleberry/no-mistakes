use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use git2::{IndexAddOption, Repository, Signature};

#[test]
fn coverage_patch_native_declaration_only_json_matches_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "native-declaration-only-base");
    let patch = rules_path("coverage-patch", "fixture", "native-declaration-only-patch");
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
        "src/CaseKind.cs",
        "src/CommentOnly.cs",
        "src/Uncovered.cs",
        "src/Unparseable.cs",
        "src/Contract.swift",
        "src/CommentOnly.swift",
        "src/Uncovered.swift",
        "src/Unparseable.swift",
    ] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    let pass_cases = [
        "csharp-decl-only",
        "csharp-comment-only",
        "swift-decl-only",
        "swift-comment-only",
    ];
    let fail_cases = [
        ("csharp-executable", 4),
        ("csharp-unparseable", 2),
        ("swift-executable", 3),
        ("swift-unparseable", 2),
    ];
    let cases: Vec<_> = pass_cases
        .iter()
        .copied()
        .chain(fail_cases.iter().map(|&(case, _)| case))
        .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))))
        .collect();
    let results =
        assert_saved_fixture_report("coverage_patch_native_declaration_only", &cases, &[], &[]);

    for pass_case in pass_cases {
        assert_eq!(results[pass_case]["exitCode"], 0, "{pass_case}");
        assert!(
            results[pass_case]["report"]["rules"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{pass_case}"
        );
    }
    for (fail_case, expected_line) in fail_cases {
        assert_eq!(results[fail_case]["exitCode"], 1, "{fail_case}");
        let rules = results[fail_case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{fail_case}");
        assert_eq!(rules[0]["target"], "unanalyzable", "{fail_case}");
        assert_eq!(rules[0]["line"], expected_line, "{fail_case}");
    }
}
