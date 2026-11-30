use super::*;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};

#[test]
fn standalone_crap_keeps_valid_records_and_routes_source_diagnostics() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    std::fs::copy(
        repository.join("fixtures/coverage/invalid_utf8.lcov"),
        root.join("invalid-utf8.lcov"),
    )
    .unwrap();
    let files = ["src/before.ts", "src/opaque.rs"].map(|file| root.join(file));
    let default = crate::config::v2::load_v2_config(root, None).unwrap();
    let default_findings = check_with_files(root, &default, &files).unwrap();
    let findings = &default_findings;
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].target.as_deref(), Some("before"));
    assert_eq!(findings[1].target.as_deref(), Some("unanalyzable"));
    assert!(findings[0].message.contains("100.0% line coverage"));
    assert!(findings[1].message.contains("could not analyze Rust macro"));

    let custom = crate::config::v2::load_v2_config(root, Some(&root.join("custom.yml"))).unwrap();
    let findings = check_with_files(root, &custom, &files).unwrap();
    assert_eq!(findings.len(), 3);
    assert!(findings.iter().any(|finding| {
        finding.target.as_deref() == Some("stale-baseline") && finding.file == "src/before.ts"
    }));
    assert!(findings
        .iter()
        .all(|finding| finding.message == "Review this source."));
    insta::assert_snapshot!(
        "coverage_and_source_diagnostic_routes",
        serde_json::to_string_pretty(&[default_findings, findings]).unwrap()
    );
}

#[test]
fn standalone_crap_reports_bad_baseline_and_propagates_diff_setup_errors() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    let paths = [root.join("src/before.ts")];
    let baseline =
        crate::config::v2::load_v2_config(root, Some(&root.join("bad-baseline.yml"))).unwrap();
    let findings = check_with_files(root, &baseline, &paths).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "broken.json");
    assert_eq!(findings[0].target.as_deref(), Some("invalid-baseline"));
    assert!(findings[0].message.contains("invalid baseline contents"));

    let diff = crate::config::v2::load_v2_config(root, Some(&root.join("diff.yml"))).unwrap();
    let error = check_with_files(root, &diff, &paths).unwrap_err();
    assert!(
        error
            .chain()
            .any(|cause| cause.to_string() == "resolve CRAP diff base"),
        "{error:#}"
    );
}

#[test]
fn rejects_bad_crap_options_and_globs_before_and_during_evaluation() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read_to_string(
        repo.join("fixtures/metrics/crap/options/malformed-applications.yml"),
    )
    .unwrap();
    let configs: Vec<NoMistakesConfig> = serde_yaml::from_str(&source).unwrap();
    assert_eq!(configs.len(), 3);
    let files = [repo.join("test-cases/rules/crap/fixture/coverage-paths/src/before.ts")];
    let sources = super::super::source_store_for_files(&files);
    for (config, expected) in configs.iter().zip(["max", "max", "glob"]) {
        let error = add_demands(&repo, config, &files, &mut BTreeMap::new()).unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
        let rule = config
            .rule_applications(RULE_ID)
            .into_iter()
            .next()
            .unwrap();
        let error = run_application(&repo, config, &files, None, &sources, rule)
            .err()
            .unwrap();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}
