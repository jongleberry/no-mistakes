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

#[test]
fn metrics_and_quality_edits_route_to_crates_and_contract_without_workspace_fallback() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo_checks = |file: &str| {
        let args = no_mistakes::impacted_checks::ImpactedChecksArgs {
            files: vec![file.into()],
            root: repo_root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: true,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        };
        let report = no_mistakes::impacted_checks::generate_impacted_checks(&args).unwrap();
        assert!(!report.fallback_triggered, "{file}");
        let mut names: Vec<String> = report
            .checks
            .into_iter()
            .filter(|check| check.command.first().map(String::as_str) == Some("cargo"))
            .map(|check| check.name)
            .collect();
        names.sort();
        names
    };

    for file in [
        "crates/no-mistakes-metrics/src/ts/declarations.rs",
        "crates/no-mistakes-rules-quality/src/complexity/evaluate.rs",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec!["rust-complexity-contract", "rust-complexity-validation"],
            "{file}",
        );
    }

    assert_eq!(
        cargo_checks("crates/no-mistakes-rules-quality/src/coverage_patch/options.rs"),
        vec![
            "rust-complexity-contract",
            "rust-complexity-validation",
            "rust-coverage-contract",
        ],
    );

    for file in [
        "fixtures/metrics/complexity/ts_decision_points.ts",
        "test-cases/rules/coverage-patch/fixture/advisory-declarations/siblings/branches.js",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec!["rust-complexity-validation"],
            "{file}"
        );
    }

    assert!(!cargo_checks(
        "test-cases/rules/coverage-patch/fixture/advisory-declarations/siblings/swap.lcov"
    )
    .iter()
    .any(|name| name == "rust-complexity-validation"),);

    assert_eq!(
        cargo_checks("crates/no-mistakes/src/codebase/rules/coverage_patch.rs"),
        vec!["rust-architecture-validation", "rust-complexity-contract"],
    );

    assert_eq!(
        cargo_checks("crates/no-mistakes/tests/quality_rules_contract.rs"),
        vec!["rust-complexity-contract"],
    );
}
