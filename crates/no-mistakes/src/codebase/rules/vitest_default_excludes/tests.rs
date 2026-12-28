use super::*;
use crate::codebase::check_facts::CheckFactPlan;

fn fixture_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/vitest-default-excludes"),
    )
}

fn load(root: &Path, config: &str) -> NoMistakesConfig {
    crate::config::v2::load_v2_config(root, Some(&root.join(config))).unwrap()
}

fn run(config: &str) -> Vec<RuleFinding> {
    let root = fixture_root();
    let config = load(&root, config);
    let files = [
        "vitest.config.ts",
        "vitest.external.ts",
        "custom.ts",
        "absent.ts",
        "suppressed.ts",
        "shadowed.ts",
        "factory.ts",
        "files-and-config.yml",
    ]
    .map(|path| root.join(path));
    let findings =
        super::super::filesystem_dispatch::run_filesystem_rules_with_config(&root, &config, &files)
            .unwrap();
    assert_eq!(check_with_files(&root, &config, &files).unwrap(), findings);
    findings
}

#[test]
fn reports_literal_overrides_and_unresolved_spreads() {
    let findings = run(".no-mistakes.yml");
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [
            ("vitest.config.ts", 10),
            ("vitest.config.ts", 14),
            ("vitest.config.ts", 21),
            ("vitest.config.ts", 22),
            ("vitest.config.ts", 23),
            ("vitest.config.ts", 24),
            ("vitest.config.ts", 25),
            ("vitest.config.ts", 27),
            ("vitest.config.ts", 34),
        ]
    );
    assert!(findings[0].message.contains("**/.git/**"));
    assert!(!findings[0].message.contains("**/node_modules/**"));
    assert!(findings[1]
        .message
        .contains("**/node_modules/**, **/.git/**"));
    assert!(findings[2..7]
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert_eq!(findings[8].message, findings[0].message);
}

#[test]
fn configured_globs_replace_defaults_and_show_the_message_first() {
    let findings = run("custom.yml");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 5);
    assert!(findings[0]
        .message
        .starts_with("Keep the generated tests excluded. Add **/dist/** to test.exclude."));
}

#[test]
fn a_bad_config_retains_other_config_findings_and_records_its_failure() {
    let root = fixture_root();
    let config = load(&root, "mixed.yml");
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let files = [root.join("vitest.external.ts")];
    let sources = super::super::source_store_for_files(&files);
    let plan = CheckFactPlan {
        vitest_default_exclude_paths: required_files(&root, &config, &files).unwrap(),
        ..Default::default()
    };
    let facts = crate::codebase::check_facts::collect_prepared_check_facts(
        &session,
        &root,
        (files.to_vec(), Vec::new()),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    assert_eq!(facts.files, files);
    let findings = check_prepared(
        &root,
        &config,
        &files,
        Some(&facts),
        &sources,
        Some(&session),
    )
    .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "vitest.external.ts");
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].file.as_deref(), Some(Path::new("malformed.ts")));
    assert_eq!(failures[0].property.as_deref(), Some("test.exclude"));
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn invalid_options_report_the_problem() {
    let root = fixture_root();
    for (config, expected_error) in [
        ("missing-config-option.yml", "options.files"),
        ("empty-config-option.yml", "options.config"),
        ("empty-files-glob.yml", "a valid non-empty glob"),
        ("invalid-files-glob.yml", "invalid glob"),
        ("empty-glob.yml", "a non-empty glob string"),
        ("nonstring-glob.yml", "requiredGlobs[0]"),
        (
            "unsupported-extension.yml",
            "a TypeScript or JavaScript file path",
        ),
    ] {
        let application =
            serde_yaml::from_str(&std::fs::read_to_string(root.join(config)).unwrap()).unwrap();
        let error = check_with_files(&root, &application, &[]).unwrap_err();
        assert!(
            format!("{error:#}").contains(expected_error),
            "{config}: {error:#}"
        );
    }

    let bad_filter: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: vitest-default-excludes
    scope: repository
    include: ["[unclosed"]
    options:
      config: vitest.config.ts
      requiredGlobs: []
"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    super::options::collect_config_errors(&root, None, &bad_filter, &mut errors);
    let config_path = root.join(".no-mistakes.yml");
    let mut with_location = Vec::new();
    super::options::collect_config_errors(
        &root,
        Some(&config_path),
        &bad_filter,
        &mut with_location,
    );
    assert_eq!(
        with_location,
        errors
            .iter()
            .map(|error| format!(".no-mistakes.yml: {error}"))
            .collect::<Vec<_>>()
    );
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(check_with_files(&root, &bad_filter, &[]).is_err());
}

#[test]
fn missing_config_source_reports_the_selected_file() {
    let root = fixture_root();
    let config = load(&root, "missing-config-file.yml");
    let error = check_with_files(&root, &config, &[]).unwrap_err();
    let failure = error.downcast_ref::<CheckInputFailure>().unwrap();
    assert_eq!(failure.file.as_deref(), Some(Path::new("nonexistent.ts")));
    assert!(failure.message.contains("failed to read"));
}

#[test]
fn out_of_scope_config_paths_are_skipped() {
    let findings = run("excluded-files.yml");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "vitest.external.ts");

    let root = fixture_root();
    let config = load(&root, "empty-required-globs.yml");
    assert!(required_files(&root, &config, &[]).unwrap().is_empty());
    assert!(check_with_files(&root, &config, &[]).unwrap().is_empty());

    let files = [root.join("factory.ts")];
    let config = load(&root, "files-empty-required-globs.yml");
    assert!(required_files(&root, &config, &files).unwrap().is_empty());
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
}

#[test]
fn files_option_checks_factory_modules_and_deduplicates_with_config() {
    let findings = run("files-and-config.yml");
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [
            ("factory.ts", 5),
            ("factory.ts", 13),
            ("factory.ts", 29),
            ("vitest.external.ts", 1),
        ]
    );
    assert!(findings[0]
        .message
        .contains("**/node_modules/**, **/.git/**"));
    assert!(findings[1].message.contains("**/.git/**"));
    assert!(!findings[1].message.contains("**/node_modules/**"));
    assert_eq!(findings[2].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn file_suppression_covers_a_malformed_config() {
    assert!(run("malformed-suppressed.yml").is_empty());
}

#[test]
fn overlapping_files_and_config_with_test_projects_report_every_line_once() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-default-excludes/fixture/overlap"),
    );
    let config = load(&root, ".no-mistakes.yml");
    let files = [
        root.join("vitest.config.ts"),
        root.join("factories/shared.ts"),
    ];
    let findings =
        super::super::filesystem_dispatch::run_filesystem_rules_with_config(&root, &config, &files)
            .unwrap();
    assert_eq!(check_with_files(&root, &config, &files).unwrap(), findings);
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [
            ("factories/shared.ts", 6),
            ("vitest.config.ts", 5),
            ("vitest.config.ts", 9),
            ("vitest.config.ts", 14),
        ]
    );
}

#[test]
fn standalone_check_keeps_the_fallback_when_lint_is_unproven() {
    let root = lint_prerequisite_root();
    let files = [root.join("vitest.config.mjs")];
    let config = load(&root, "unproven.yml");
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn combined_check_keeps_the_fallback_outside_the_candidate_inventory() {
    let root = lint_prerequisite_root();
    let config = load(&root, "unproven.yml");
    let findings =
        super::super::filesystem_dispatch::run_filesystem_rules_with_config(&root, &config, &[])
            .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn standalone_lint_fact_collection_stays_in_vitest_scope() {
    let fixture = crate::test_support::materialize_saved_fixture(&lint_prerequisite_root());
    let root = normalize_path(fixture.path());
    let selected = root.join("vitest.config.mjs");
    let unrelated = root.join("factories.mjs");
    let config = load(&root, "repository-lint.yml");
    crate::ast::begin_parse_count(&root);
    let findings = check_with_files(&root, &config, &[selected.clone(), unrelated.clone()]);
    let parses = crate::ast::finish_parse_count(&root);
    assert!(findings.unwrap().is_empty());
    assert_eq!(parses.get(&selected), Some(&1));
    assert!(!parses.contains_key(&unrelated), "{parses:#?}");
}

fn lint_prerequisite_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-default-excludes/lint-prerequisite"),
    )
}
