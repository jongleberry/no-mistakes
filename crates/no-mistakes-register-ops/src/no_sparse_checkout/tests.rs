use super::*;

// Output cases moved to cli_rra_snapshot_no_sparse_checkout.

fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = no_mistakes_core::codebase::ts_source::discover_files(
        root,
        &config.filesystem.skip_directories,
    );
    check_with_files(root, config, &files)
}

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    core_rules::check_with_borrowed_source_store(
        root,
        config,
        all_files,
        |root, config, all_files, sources| {
            check_with_files_sources_and_deferred_suppression(
                root, config, all_files, sources, false,
            )
        },
    )
}

fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, all_files, sources, None, defer_suppression)
        .map(|output| output.findings)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-sparse-checkout/fixture")
        .join(name)
}

fn review_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/repository-guard-review")
        .join(name)
}

#[test]
fn default_paths_report_sparse_checkout() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let files = vec![root.join(".github/workflows/ci.yml")];
    assert_eq!(check_with_files(&root, &config, &files).unwrap().len(), 1);
}

#[test]
fn public_check_handles_a_nested_fixture_root() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    // The fixture is inside this repository's Git worktree; public discovery
    // must still be safe when the requested root is a nested directory.
    assert!(check(&root, &config).unwrap().is_empty());
}

#[test]
fn invalid_include_glob_is_a_configuration_error() {
    let root = fixture("fail");
    let mut config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    config
        .rules
        .push(no_mistakes_core::config::v2::schema::RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
            options: serde_yaml::from_str("include: ['[']").unwrap(),
            ..Default::default()
        });
    let error =
        check_with_files(&root, &config, &[root.join(".github/workflows/ci.yml")]).unwrap_err();
    assert!(error.to_string().contains("options.include"), "{error:#}");
}

#[test]
fn reports_both_checkout_inputs_and_ignores_non_checkout_step_content() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let both =
        check_with_files(&root, &config, &[root.join(".github/workflows/both.yml")]).unwrap();
    assert_eq!(both.len(), 2, "{both:?}");
    let targets: std::collections::BTreeSet<_> = both
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        ["sparse-checkout", "sparse-checkout-cone-mode"]
            .into_iter()
            .collect()
    );
    assert!(check_with_files(
        &root,
        &config,
        &[root.join(".github/workflows/ignored.yml")]
    )
    .unwrap()
    .is_empty());
}

#[test]
fn malformed_selected_yaml_is_reported() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let findings =
        check_with_files(&root, &config, &[root.join(".github/workflows/bad.yml")]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("invalid YAML"), "{findings:?}");
}

#[test]
fn scalar_yaml_is_ignored_without_a_finding() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    assert!(
        check_with_files(&root, &config, &[root.join(".github/workflows/scalar.yml")])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn line_suppression_uses_the_matching_checkout_step_not_an_earlier_ignored_key() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let file = root.join(".github/workflows/mixed.yml");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
    let direct = check_with_files_sources_and_deferred_suppression(
        &root,
        &config,
        std::slice::from_ref(&file),
        &sources,
        false,
    )
    .unwrap();
    assert!(direct.is_empty(), "{direct:?}");
    let deferred =
        check_with_files_sources_and_deferred_suppression(&root, &config, &[file], &sources, true)
            .unwrap();
    assert_eq!(deferred.len(), 1, "{deferred:?}");
    assert_eq!(deferred[0].line, 12, "{deferred:?}");
}

#[test]
fn file_disable_skips_the_entire_workflow() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    assert!(check_with_files(
        &root,
        &config,
        &[root.join(".github/workflows/disabled.yml")]
    )
    .unwrap()
    .is_empty());
}

#[test]
fn workflow_shapes_without_checkout_inputs_are_clean() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let files = [
        root.join(".github/workflows/non-mapping-job.yml"),
        root.join(".github/workflows/missing-steps.yml"),
        root.join(".github/workflows/checkout-without-with.yml"),
    ];
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
}

#[test]
fn unreadable_selected_workflow_follows_policy_and_records_gap() {
    let root = no_mistakes_core::test_support::rule_fixture_root("unreadable-selected-files");
    let missing = root.join(".github/workflows/missing.yml");
    let latin1 = root.join(".github/workflows/latin1.yml");
    let unselected = root.join("notes/unselected.txt");
    let files = vec![missing.clone(), latin1, unselected];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let run_policy = |yaml: &str| {
        let config: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        let session = AnalysisSession::disabled();
        let out =
            diagnostics_prepared(&root, &config, &files, &sources, Some(&session), false).unwrap();
        (out, session.check_file_analysis_gaps())
    };
    let (report, report_gaps) =
        run_policy("rules:\n  - rule: no-sparse-checkout\n    scope: repository\n");
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].file, ".github/workflows/missing.yml");
    assert_eq!(report.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(report.findings[0].message.contains("cannot read source"));
    assert!(report.advisories.is_empty());
    assert_eq!(report_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (advise, advise_gaps) = run_policy(
        "rules:\n  - rule: no-sparse-checkout\n    scope: repository\n    options: { unanalyzable: advise }\n",
    );
    assert!(advise.findings.is_empty());
    assert_eq!(advise.advisories, report.findings);
    assert_eq!(advise_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (ignore, ignore_gaps) = run_policy(
        "rules:\n  - rule: no-sparse-checkout\n    scope: repository\n    options: { unanalyzable: ignore }\n",
    );
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
    assert_eq!(ignore_gaps, vec![(RULE_ID.to_string(), missing)]);

    let unselected_only = [root.join("notes/unselected.txt")];
    let unselected_sources =
        no_mistakes_core::codebase::rules::source_store_for_files(&unselected_only);
    let config: NoMistakesConfig =
        serde_yaml::from_str("rules:\n  - rule: no-sparse-checkout\n    scope: repository\n")
            .unwrap();
    let session = AnalysisSession::disabled();
    let out = diagnostics_prepared(
        &root,
        &config,
        &unselected_only,
        &unselected_sources,
        Some(&session),
        false,
    )
    .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());
    assert!(session.check_file_analysis_gaps().is_empty());
    assert_eq!(unselected_sources.physical_read_count(), 0);
}

#[test]
fn each_checkout_step_maps_its_own_inputs_and_line_suppression() {
    let root = fixture("fail");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let file = root.join(".github/workflows/two-checkouts.yml");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
    let deferred = check_with_files_sources_and_deferred_suppression(
        &root,
        &config,
        std::slice::from_ref(&file),
        &sources,
        true,
    )
    .unwrap();
    let lines: std::collections::BTreeSet<_> =
        deferred.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [6, 7, 11].into_iter().collect(), "{deferred:?}");
    let direct =
        check_with_files_sources_and_deferred_suppression(&root, &config, &[file], &sources, false)
            .unwrap();
    let direct_lines: std::collections::BTreeSet<_> =
        direct.iter().map(|finding| finding.line).collect();
    assert_eq!(direct_lines, [6, 7].into_iter().collect(), "{direct:?}");
}

#[test]
fn non_yaml_file_is_not_checked_even_when_selected() {
    let root = fixture("custom");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let file = root.join("ci/no-mistakes-workflows/check.txt");
    assert!(check_with_files(&root, &config, &[file])
        .unwrap()
        .is_empty());
}

#[test]
fn source_locations_ignore_comment_and_script_decoys_for_mixed_case_checkout() {
    let root = review_fixture("no-sparse-checkout");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let file = root.join(".github/workflows/comment-and-script.yml");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&file));

    let direct = check_with_files_sources_and_deferred_suppression(
        &root,
        &config,
        std::slice::from_ref(&file),
        &sources,
        false,
    )
    .unwrap();
    assert_eq!(direct.len(), 1, "{direct:?}");
    assert_eq!(direct[0].line, 22, "{direct:?}");

    let deferred =
        check_with_files_sources_and_deferred_suppression(&root, &config, &[file], &sources, true)
            .unwrap();
    assert_eq!(deferred.len(), 5, "{deferred:?}");
    assert_eq!(deferred[0].line, 17, "{deferred:?}");
    assert_eq!(deferred[1].line, 22, "{deferred:?}");
    assert_eq!(deferred[2].line, 28, "{deferred:?}");
    assert_eq!(deferred[3].line, 38, "{deferred:?}");
    assert_eq!(deferred[4].line, 42, "{deferred:?}");
}

#[test]
fn source_locations_follow_semantic_yaml_across_physical_lines() {
    let root = review_fixture("no-sparse-checkout");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let file = root.join(".github/workflows/continuations.yml");
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&file));

    let direct = check_with_files_sources_and_deferred_suppression(
        &root,
        &config,
        std::slice::from_ref(&file),
        &sources,
        false,
    )
    .unwrap();
    assert!(direct.is_empty(), "{direct:?}");

    let deferred =
        check_with_files_sources_and_deferred_suppression(&root, &config, &[file], &sources, true)
            .unwrap();
    assert_eq!(deferred.len(), 4, "{deferred:?}");
    assert_eq!(deferred[0].line, 6, "{deferred:?}");
    assert_eq!(deferred[1].line, 15, "{deferred:?}");
    assert_eq!(deferred[2].line, 25, "{deferred:?}");
    assert_eq!(deferred[3].line, 31, "{deferred:?}");
}
