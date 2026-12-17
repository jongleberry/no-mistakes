use no_mistakes::codebase::rules::{
    self, github_actions_job_timeouts, github_actions_reusable_workflow_permissions,
    github_actions_runner_policy, github_actions_step_timeouts,
    github_actions_test_timeout_literals, run_filesystem_rules, source_store_for_files,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes::config::v2::{load_v2_config, Effort, NoMistakesConfig};
use no_mistakes::diagnostics::InvocationObserver;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn configured_actions_rules_dispatch_saved_fixtures_across_families() {
    let rules_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (dir_name, fixture_rel, config_rel, expected_rule) in [
        (
            "github-actions-runner-policy",
            "fixture/matrix-scalars",
            Some("configs/matrix-scalars.yml"),
            "github-actions-runner-policy",
        ),
        (
            "github-actions-job-permissions",
            "fixture/fail",
            Some("configs/default.yml"),
            "github-actions-job-permissions",
        ),
        (
            "github-actions-no-poll-wait-job",
            "fixture/report",
            Some("configs/report.yml"),
            "github-actions-no-poll-wait-job",
        ),
        (
            "github-actions-secret-allowlist",
            "fixture/fail",
            None,
            "github-actions-secret-allowlist",
        ),
        (
            "github-actions-consistent-action-pins",
            "fixture/fail",
            None,
            "github-actions-consistent-action-pins",
        ),
    ] {
        let dir = rules_dir.join(dir_name);
        let root = dir.join(fixture_rel);
        let config_path = config_rel.map(|rel| dir.join(rel));
        let findings = run_filesystem_rules(&root, config_path.as_deref()).unwrap();
        assert!(
            findings.iter().any(|finding| finding.rule == expected_rule),
            "expected at least one finding for {expected_rule}, got {findings:?}"
        );
    }
}

#[test]
fn checkout_credentials_prepare_rule_analysis_obeys_policy_and_effort() {
    use no_mistakes::codebase::rules::{
        analysis_policy, github_actions_checkout_credentials, source_store_for_files,
    };
    use no_mistakes::codebase::ts_source::discover_files;
    use no_mistakes::config::v2::{Effort, NoMistakesConfig, Unanalyzable};

    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/github-actions-checkout-credentials/fixture/unanalyzable",
        ),
    );
    let files = discover_files(&root, &[]);
    let original: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    for effort in [Effort::Low, Effort::Max] {
        for policy in [
            Unanalyzable::Report,
            Unanalyzable::Advise,
            Unanalyzable::Ignore,
        ] {
            let mut config = original.clone();
            config.rules[0].options = serde_yaml::from_str("{}").unwrap();
            config.rules[0].options["effort"] = serde_yaml::to_value(effort).unwrap();
            config.rules[0].options["unanalyzable"] = serde_yaml::to_value(policy).unwrap();
            let sources = source_store_for_files(&files);
            analysis_policy::prepare_rule_analysis(&root, &mut config, &files, &sources).unwrap();
            assert_eq!(
                config.analysis_warnings.len(),
                usize::from(effort == Effort::Low)
            );
            let _output = github_actions_checkout_credentials::diagnostics_with_files_and_sources(
                &root, &config, &files, &sources, false,
            )
            .unwrap();
            let workflow_dir = root.join(".github").join("workflows");
            assert_eq!(
                sources.physical_read_count(),
                files
                    .iter()
                    .filter(|path| path.extension().is_some_and(|ext| ext == "yml")
                        && path.parent() == Some(workflow_dir.as_path()))
                    .count()
            );
        }
    }
}

fn prepared_job_timeout_effort(name: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-job-timeouts/fixture/effort-policy"),
    );
    let mut config = load_v2_config(&root, Some(Path::new(name))).unwrap();
    let files = [
        "ci",
        "other",
        "suppressed-file",
        "suppressed-line",
        "suppressed-next",
    ]
    .map(|s| root.join(format!(".github/workflows/{s}.yml")))
    .to_vec();
    let sources = source_store_for_files(&files);
    rules::analysis_policy::prepare_rule_analysis(&root, &mut config, &files, &sources).unwrap();
    (root, config, files)
}

fn effort_job_timeout_findings(
    name: &str,
) -> (
    NoMistakesConfig,
    Vec<no_mistakes_rule_kernel::finding::RuleFinding>,
) {
    let (root, config, files) = prepared_job_timeout_effort(name);
    let sources = source_store_for_files(&files);
    let findings = github_actions_job_timeouts::check_with_files_and_sources_deferred(
        &root, &config, &files, &sources, false,
    )
    .unwrap();
    (config, findings)
}

#[test]
fn job_timeouts_effort_policy_prepares_partner_bounds_and_fallbacks() {
    let (config, low) = effort_job_timeout_findings("low.yml");
    let (_, max) = effort_job_timeout_findings("max.yml");
    assert!(config.analysis_warnings.is_empty() && config.analysis_fallbacks.is_empty());
    assert_eq!(
        config
            .effective_rule_analysis(&config.rules[0])
            .unwrap()
            .effort,
        Effort::Low
    );
    assert_eq!(max.len(), low.len() + 2, "max={max:?}; low={low:?}");
    assert!(low.iter().all(|f| max.contains(f)));
    for needle in [
        "metadata-only",
        "tighter",
        "step timeout sum",
        "no timeout-minutes",
        "no supported literal upper bound",
    ] {
        assert!(low.iter().any(|f| f.message.contains(needle)));
    }
    assert!(!low
        .iter()
        .any(|f| f.message.contains("step \"dynamic\"") || f.message.contains("step \"over\"")));

    let (root, config, files) = prepared_job_timeout_effort("low.yml");
    let sources = source_store_for_files(&files);
    let partner = github_actions_step_timeouts::diagnostics_with_files_and_sources(
        &root, &config, &files, &sources, false,
    )
    .unwrap()
    .findings;
    assert!(partner
        .iter()
        .any(|f| f.message.contains("over the 5-minute cap")));
    assert!(partner
        .iter()
        .any(|f| f.message.contains("positive literal number")));

    for name in [
        "missing",
        "disabled",
        "narrowed",
        "excluded",
        "allowed",
        "unsupported-tests",
        "suppressed-file",
        "suppressed-line",
        "suppressed-next",
    ] {
        let (config, findings) = effort_job_timeout_findings(&format!("{name}.yml"));
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            Effort::Max,
            "{name}"
        );
        assert_eq!(config.analysis_fallbacks.len(), 1, "{name}");
        assert!(config.analysis_warnings.iter().any(|w| w
            .contains("github-actions-step-timeouts")
            && w.contains("falling back to max")));
        assert!(findings.iter().any(|f| f.message.contains("step \"over\"")));
    }
    for name in [
        "multiple.yml",
        "default-cap.yml",
        "clamped-cap.yml",
        "default-options.yml",
    ] {
        let (config, findings) = effort_job_timeout_findings(name);
        assert!(config.analysis_fallbacks.is_empty(), "{name}");
        assert!(
            findings.iter().all(|f| max.contains(f))
                && findings.iter().any(|f| f.message.contains("step \"over\""))
        );
    }
    assert_eq!(effort_job_timeout_findings("options-include.yml").1, low);
    assert!(!effort_job_timeout_findings("minimum-cap.yml")
        .1
        .iter()
        .any(|f| f.message.contains("step \"tighter\"")));
    assert_eq!(effort_job_timeout_findings("explicit-max.yml").1, max);

    let (unprepped_root, _, files) = prepared_job_timeout_effort("low.yml");
    let raw = load_v2_config(&unprepped_root, Some(Path::new("low.yml"))).unwrap();
    let sources = source_store_for_files(&files);
    assert_eq!(
        github_actions_job_timeouts::check_with_files_and_sources_deferred(
            &unprepped_root,
            &raw,
            &files,
            &sources,
            false
        )
        .unwrap(),
        max
    );
}

#[test]
fn job_timeouts_full_check_prepares_partner_coverage_and_honors_effort_overrides() {
    let saved = crate::saved_fixture::materialize_path(&prepared_job_timeout_effort("low.yml").0);
    let report = |name: &str, effort| {
        no_mistakes::check_runner::run_all_with_options(
            saved.path().to_path_buf(),
            Some(name.into()),
            None,
            false,
            false,
            no_mistakes::check_runner::AnalysisOptions {
                effort,
                include_sql_verdicts: false,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let low = report("low.yml", None);
    let max = report("low.yml", Some(Effort::Max));
    let public = run_filesystem_rules(saved.path(), Some(&saved.path().join("low.yml"))).unwrap();
    assert_eq!(public, max.rules);
    assert!(low.analysis_fallbacks.is_empty());
    assert!(
        low.rules.iter().all(|f| max.rules.contains(f)) && max.rules.len() == low.rules.len() + 2
    );
    assert_eq!(report("explicit-max.yml", None).rules, max.rules);
    for name in ["missing.yml", "narrowed.yml", "suppressed-next.yml"] {
        let fallback = report(name, None);
        assert_eq!(fallback.analysis_fallbacks.len(), 1, "{name}");
        assert!(fallback
            .rules
            .iter()
            .any(|f| f.message.contains("step \"over\"")));
    }
}

#[test]
fn test_timeout_literals_file_disable_checks_shared_header_before_allow() {
    let root =
        normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/github-actions-test-timeout-literals/fixture/file-disabled",
        ));
    let path = root.join(".github/workflows/ci.test.mts");
    let files = std::slice::from_ref(&path);
    let config = load_v2_config(&root, None).unwrap();
    let observer = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(files)),
        Some(Arc::clone(&observer)),
    );
    let findings = github_actions_test_timeout_literals::check_with_files_and_sources(
        &root, &config, files, &sources, false,
    )
    .unwrap();
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule == "unused-allow-entry"),
        "{findings:?}"
    );
    let work = observer.snapshot().work;
    assert_eq!(work.get("suppression.header_builds"), Some(&1));
    assert_eq!(work.get("suppression.line_index_builds"), None);
    assert_eq!(work.get("suppression.standalone_fallbacks"), None);
}

#[test]
fn source_store_invalid_utf8_failure_retains_bytes_for_directives_without_reread() {
    let path = normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/github-actions-script-expressions/fixture/unreadable-input/.github/workflows/suppressed-file.yml",
    ));
    let sources = source_store_for_files(std::slice::from_ref(&path));
    let first = sources.read_path(&path).unwrap_err();
    let second = sources.read_path(&path).unwrap_err();
    assert!(Arc::ptr_eq(&first, &second));
    let retained = first
        .get_ref()
        .unwrap()
        .downcast_ref::<std::string::FromUtf8Error>()
        .unwrap();
    assert!(retained
        .as_bytes()
        .starts_with(b"# no-mistakes-disable-file"));
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn download_integrity_shell_source_requires_git_tracked_membership() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-download-integrity/fixture/shell-source");
    let fixture = crate::saved_fixture::materialize_path(&source);
    let config: NoMistakesConfig = serde_yaml::from_str(
        &std::fs::read_to_string(source.join("../../configs/shell-source.yml")).unwrap(),
    )
    .unwrap();
    let find_scripts = || {
        rules::github_actions_download_integrity::check(fixture.path(), &config)
            .unwrap()
            .into_iter()
            .map(|f| f.file)
            .filter(|f| f.ends_with(".sh"))
            .collect::<Vec<_>>()
    };
    assert!(find_scripts().is_empty());
    let tracked = ".github/actions/tool/install.sh";
    assert!(std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(fixture.path())
        .status()
        .unwrap()
        .success());
    assert!(std::process::Command::new("git")
        .args(["add", "-f", tracked])
        .current_dir(fixture.path())
        .status()
        .unwrap()
        .success());
    assert_eq!(find_scripts(), [tracked]);
}

#[test]
fn runner_policy_and_permissions_share_one_positional_workflow_parse() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-runner-policy/fixture/main"),
    )
    .canonicalize()
    .unwrap();
    let files = [root.join(".github/workflows/ci.yml")];
    let observer = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n  - rule: github-actions-reusable-workflow-permissions\n    scope: repository\n",
    )
    .unwrap();
    github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root, &config, &files, &sources, true,
    )
    .unwrap();
    let report = github_actions_reusable_workflow_permissions::diagnostics_with_files_and_sources(
        &root, &config, &files, &sources, true,
    )
    .unwrap();
    assert!(report
        .findings
        .iter()
        .any(|f| f.message.contains("local workflow was not found")));
    let work = observer.verbose_snapshot().unwrap().work;
    assert_eq!(sources.physical_read_count(), 1);
    assert_eq!(
        (
            work["yaml.positional_parses"],
            work["yaml.cache_hits"],
            work["yaml.parses"]
        ),
        (1, 1, 1)
    );
}
