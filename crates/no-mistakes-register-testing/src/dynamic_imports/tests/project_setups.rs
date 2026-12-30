#[path = "project_cases.rs"]
mod project_cases;
use super::*;
use std::path::Path;

#[test]
fn selected_vitest_exclusions_apply_per_execution() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/selected-vitest-excludes/fixture"),
    );
    for (config_file, expected) in project_cases::exclusions() {
        let config_path = root.join(config_file);
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
        let files = no_mistakes_core::codebase::ts_source::discover_files(
            &root,
            &config.filesystem.skip_directories,
        );
        let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                imports: true,
                dynamic_imports: true,
                source: true,
                ..Default::default()
            },
        );
        // A's setup mocks the target, but B executes without that setup.
        // The file excluded by both projects must never contribute a finding.
        assert_scoped_findings(&check(&root, &config, None).unwrap(), &expected);
        assert_scoped_findings(
            &check_with_facts(&root, &config, None, &facts).unwrap(),
            &expected,
        );
        assert_scoped_findings(
            &run_prepared_graph_check(&root, Some(&config_path), None, &facts).unwrap(),
            &expected,
        );
    }
}

fn project_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports-project-setups",
        ),
    )
}

fn assert_scoped_findings(findings: &[RuleFinding], expected: &[&str]) {
    let files = findings
        .iter()
        .map(|finding| finding.file.as_str())
        .collect::<HashSet<_>>();
    assert_eq!(files, expected.iter().copied().collect(), "{findings:?}");
}

#[test]
fn explicit_project_setups_use_imported_helpers_without_cross_project_leakage() {
    let root = project_fixture();
    for (config_file, expected) in project_cases::setups() {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(config_file)))
                .unwrap();
        let files = no_mistakes_core::codebase::ts_source::discover_files(
            &root,
            &config.filesystem.skip_directories,
        );
        let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                imports: true,
                dynamic_imports: true,
                source: true,
                ..Default::default()
            },
        );
        assert_scoped_findings(&check(&root, &config, None).unwrap(), &expected);
        assert_scoped_findings(
            &check_with_facts(&root, &config, None, &facts).unwrap(),
            &expected,
        );
        assert_scoped_findings(
            &run_prepared_graph_check(&root, Some(&root.join(config_file)), None, &facts).unwrap(),
            &expected,
        );
    }
}

#[test]
fn explicit_project_setups_reject_missing_and_escaping_paths() {
    let root = project_fixture();
    let invalid = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-invalid.yml")),
    )
    .unwrap_err();
    assert!(invalid
        .to_string()
        .contains("invalid repository-relative path"));
    for (name, expected) in [
        (
            ".no-mistakes-missing.yml",
            "missing from the analysis file inventory",
        ),
        (
            ".no-mistakes-ignored.yml",
            "missing from the analysis file inventory",
        ),
    ] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap();
        let error = check(&root, &config, None).unwrap_err();
        assert!(error.to_string().contains(expected), "{name}: {error}");
        let files = no_mistakes_core::codebase::ts_source::discover_files(
            &root,
            &config.filesystem.skip_directories,
        );
        let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                imports: true,
                dynamic_imports: true,
                source: true,
                ..Default::default()
            },
        );
        let error = check_with_facts(&root, &config, None, &facts).unwrap_err();
        assert!(error.to_string().contains(expected), "{name}: {error}");
    }
}

#[test]
fn imported_setup_helper_fact_failures_are_reported() {
    let root = project_fixture();
    let helper = root.join("test-helpers/web-mocks.mts");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    for (replacement, expected) in [
        (None, "prepared graph facts are missing"),
        (
            Some({
                let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
                facts.parse_error = Some("fixture parse error".to_string());
                facts
            }),
            "web-mocks.mts: fixture parse error",
        ),
        (
            Some(no_mistakes_core::codebase::check_facts::CheckFileFacts::default()),
            "missing dynamic import facts for imported setup helper",
        ),
    ] {
        let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
        let mut facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                imports: true,
                dynamic_imports: true,
                source: true,
                ..Default::default()
            },
        );
        facts.ts.remove(&helper);
        let expect_helper_path = replacement.is_some();
        if let Some(replacement) = replacement {
            facts.ts.insert(helper.clone(), replacement.into());
        }
        let error = check_with_facts(&root, &config, None, &facts).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        if expect_helper_path {
            assert!(error.to_string().contains("web-mocks.mts"), "{error}");
        }
    }
}

#[test]
fn mocked_nested_setup_helper_does_not_require_its_facts() {
    let root = project_fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-nested-cut.yml")),
    )
    .unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let mut facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        files,
        no_mistakes_core::codebase::check_facts::CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    facts
        .ts
        .insert(root.join("test-helpers/nested-second.mts"), {
            let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
            facts.parse_error = Some("fixture parse error".to_string());
            facts.into()
        });
    assert_scoped_findings(
        &check_with_facts(&root, &config, None, &facts).unwrap(),
        &["nested/nested.test.mts"],
    );
}

#[test]
fn unnamed_vitest_and_implicit_jest_keep_their_independent_executions() {
    for (kind, selected, expected) in [
        ("unnamed", false, vec!["tests/sample.test.mts"]),
        ("unnamed", true, vec![]),
        ("implicit-jest", false, vec!["tests/sample.test.mts"]),
    ] {
        let root = project_fixture()
            .parent()
            .unwrap()
            .join("test-no-unmocked-dynamic-imports-runner-executions")
            .join(kind);
        let path = selected.then(|| root.join(".no-mistakes-selected.yml"));
        let config = no_mistakes_core::config::v2::load_v2_config(&root, path.as_deref()).unwrap();
        let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
        let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                imports: true,
                dynamic_imports: true,
                source: true,
                ..Default::default()
            },
        );
        for findings in [
            check(&root, &config, None).unwrap(),
            check_with_facts(&root, &config, None, &facts).unwrap(),
            run_prepared_graph_check(&root, path.as_deref(), None, &facts).unwrap(),
        ] {
            assert_scoped_findings(&findings, &expected);
            assert_eq!(findings.len(), expected.len(), "{kind}: {findings:?}");
            for finding in findings {
                assert_eq!(finding.target.as_deref(), Some("src/target.mts"));
            }
        }
    }
}

#[test]
fn runner_targets_do_not_hide_undeclared_resource_projects() {
    let selected = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/selected-vitest-excludes/fixture");
    for (root, config) in [
        (selected, ".no-mistakes-missing-app-include.yml"),
        (project_fixture(), ".no-mistakes-stale-app.yml"),
    ] {
        let error = no_mistakes_core::config::v2::load_v2_config(&root, Some(Path::new(config)))
            .unwrap_err();
        assert!(
            error.to_string().contains("undeclared project `missing`"),
            "{error}"
        );
    }
}
