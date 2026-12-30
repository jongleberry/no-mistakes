use no_mistakes::check_runner::{run_all_with_evidence, CheckResults};
use no_mistakes::check_tasks::run_filesystem_rules_check_with_facts;
use no_mistakes::codebase::ts_source::{walk_files, VisiblePathSnapshot};
use no_mistakes::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes::config::v2::NoMistakesConfig;
use no_mistakes_core::codebase::rules;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

fn initialize_git(root: &Path) {
    for args in [
        &["init", "-q", "--initial-branch=main"][..],
        &["add", "."][..],
    ] {
        let output = Command::new("git")
            .args(args)
            .current_dir(root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn redirect_task_keeps_standalone_preparation_suppression_and_disabled_paths() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/nextjs-redirect-destinations/fixture/low-path-alias")
        .canonicalize()
        .unwrap();
    let files = walk_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let mut configured = NoMistakesConfig::default();
    configured.rules.push(RuleDef {
        rule: rules::NEXTJS_REDIRECT_DESTINATIONS.into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{ effort: low, unanalyzable: advise }").unwrap(),
        ..Default::default()
    });
    rules::analysis_policy::prepare_rule_analysis(&root, &mut configured, &files, &sources)
        .unwrap();
    for enabled in [false, true] {
        for has_rule in [false, true] {
            for deferred in [false, true] {
                let empty = NoMistakesConfig::default();
                let config = if has_rule { &configured } else { &empty };
                let result = run_filesystem_rules_check_with_facts(
                    &root,
                    config,
                    enabled,
                    &files,
                    rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
                        dependency_graph: None,
                        session: None,
                        snapshot: &snapshot,
                        next_config_resolver: None,
                        vitest_catalog: None,
                        sources: std::sync::Arc::clone(&sources),
                        workflow_documents: None,
                        tsconfig_gate_project_inputs: None,
                        config_path: None,
                    },
                    None,
                    deferred,
                )
                .unwrap();
                let expected = if enabled && has_rule { 2 } else { 0 };
                assert_eq!(result.findings.len(), expected);
                assert_eq!(result.advisories.len(), expected);
                assert!(result.warning.is_none());
            }
        }
    }
}

#[test]
fn aggregate_storybook_resolves_visible_package_tsconfigs_independently() {
    let dir = no_mistakes_core::test_support::materialize_gitignore_fixture(
        "storybook-project-tsconfigs",
    );
    initialize_git(dir.path());

    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let storybook = results
        .rules
        .iter()
        .filter(|finding| finding.rule == rules::REQUIRE_STORYBOOK_STORIES)
        .collect::<Vec<_>>();

    assert_eq!(storybook.len(), 1, "{storybook:#?}");
    assert_eq!(storybook[0].file, "packages/ignored/src/Button.tsx");
    assert_eq!(
        storybook[0].target.as_deref(),
        Some("src/Button.tsx#Button")
    );
}

#[test]
fn aggregate_storybook_resolves_package_local_story_and_reexport_aliases() {
    let dir =
        no_mistakes_core::test_support::materialize_gitignore_fixture("storybook-workspace-alias");
    initialize_git(dir.path());

    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let storybook = results
        .rules
        .iter()
        .filter(|finding| finding.rule == rules::REQUIRE_STORYBOOK_STORIES)
        .collect::<Vec<_>>();

    assert!(storybook.is_empty(), "{storybook:#?}");
}

#[test]
fn aggregate_next_config_uses_the_importing_packages_path_alias() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/nextjs-config-path-alias");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();
    assert_eq!(results.rules.len(), 1, "{:?}", results.rules);
    let finding = &results.rules[0];
    assert_eq!(finding.file, "packages/web/next-shared.ts");
    assert!(finding.message.contains("redirect destination '/gone'"));
}

#[test]
fn aggregate_next_config_admits_configured_project_tsconfig_without_a_workspace() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/nextjs-config-path-alias-project");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();
    assert_eq!(results.rules.len(), 1, "{:?}", results.rules);
    assert_eq!(results.rules[0].file, "packages/web/next-shared.ts");
    assert!(results.rules[0]
        .message
        .contains("redirect destination '/gone'"));
}

#[test]
fn boundary_reuses_msbuild_between_scope_and_diagnostics() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/native")
        .canonicalize()
        .unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
    no_mistakes::ast::with_request_parse_cache(|| {
        run_all_with_evidence(
            root.clone(),
            Some(root.join("shared-evaluation.yml")),
            None,
            false,
            false,
        )
    })
    .unwrap();

    // One configured project, requested by discovery, native selection and diagnostics.
    let work = observer.snapshot().work;
    assert_eq!(work.get("msbuild.launches"), Some(&1));
    assert_eq!(work.get("msbuild.evaluations"), Some(&1));
    assert_eq!(work.get("msbuild.requests"), Some(&3));
}

#[test]
fn msbuild_failure_is_visible_with_static_results() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/native")
        .canonicalize()
        .unwrap();
    for (config, consumer) in [
        ("static-evaluation.yml", "dotnet"),
        ("filter-evaluation.yml", "dotnet-test-filter"),
    ] {
        let report =
            run_all_with_evidence(root.clone(), Some(root.join(config)), None, false, false)
                .unwrap();
        assert_eq!(report.incomplete.len(), 1);
        let failure = &report.incomplete[0];
        assert_eq!(failure.consumer, consumer);
        assert!(failure.message.contains("Static.csproj"), "{failure:?}");
        assert!(failure.message.contains("static project analysis"));
        assert_eq!(report.has_blocking_incomplete(), consumer == "dotnet");
        assert_eq!(report.rules.is_empty(), consumer == "dotnet-test-filter");
    }
}
