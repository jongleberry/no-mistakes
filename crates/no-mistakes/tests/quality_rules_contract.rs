use no_mistakes::codebase::rules::{
    run_filesystem_rules, rust_max_lines_per_file, rust_no_inline_tests,
};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn configured_quality_rules_dispatch_saved_fixtures_to_metrics_and_evaluators() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (rule, fixture, expected_files) in [
        ("complexity", "mixed", &["src/app.ts", "src/service.rs"][..]),
        ("crap", "project", &["src/delivery.ts"][..]),
        ("duplication", "project", &["src/refund.ts"][..]),
    ] {
        let root = rules.join(rule).join("fixture").join(fixture);
        let findings = run_filesystem_rules(&root, None).unwrap();
        for expected_file in expected_files {
            assert!(
                findings
                    .iter()
                    .any(|finding| finding.rule == rule && finding.file == *expected_file),
                "{rule} ({expected_file}): {findings:?}"
            );
        }
    }
}

#[test]
fn configured_rust_source_rules_report_saved_fixture_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let locations: Vec<_> = findings
        .iter()
        .map(|finding| (finding.rule.as_str(), finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(
        locations,
        [
            ("rust-max-lines-per-file", "src/lib.rs", 1),
            ("rust-no-inline-allows", "src/lib.rs", 1),
            ("rust-no-inline-tests", "src/lib.rs", 6),
        ]
    );
}

#[test]
fn standalone_rust_source_rules_emit_findings_in_file_order() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    type Check = fn(
        &Path,
        &NoMistakesConfig,
    ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>>;
    for (rule, config, check) in [
        (
            "rust-max-lines-per-file",
            "sort-by-file.yml",
            rust_max_lines_per_file::check as Check,
        ),
        (
            "rust-no-inline-tests",
            "repository.yml",
            rust_no_inline_tests::check as Check,
        ),
    ] {
        let root = rules.join(rule).join("fixture/sort-by-file");
        let config_path = rules.join(rule).join("configs").join(config);
        let config: NoMistakesConfig =
            serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
        let findings = check(&root, &config).unwrap();
        let locations: Vec<_> = findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect();
        let expected: &[(&str, usize)] = if rule == "rust-max-lines-per-file" {
            &[("a.rs", 1), ("b.rs", 1)]
        } else {
            &[("a.rs", 1), ("a.rs", 3), ("b.rs", 1)]
        };
        assert_eq!(locations, expected, "{rule}");
    }
}

#[test]
fn configured_coverage_patch_rule_dispatches_saved_fixture() {
    let fixture_root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/coverage-patch/fixture");
    let work = crate::saved_fixture::materialize_path(&fixture_root.join("base"));
    let root = work.path();
    let repo = git2::Repository::init(root).unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let sig = git2::Signature::now("test", "test@example.com").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "base", &tree, &[])
        .unwrap();
    std::fs::copy(
        fixture_root.join("patch/src/main.ts"),
        root.join("src/main.ts"),
    )
    .unwrap();
    let findings = run_filesystem_rules(root, Some(&root.join("strict.yml"))).unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule == "coverage-patch" && finding.file == "src/main.ts"),
        "expected coverage-patch finding on src/main.ts, got {findings:#?}"
    );
}
