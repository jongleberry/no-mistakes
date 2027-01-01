use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn check(name: &str, config: &str, jobs: &str) -> (i32, serde_json::Value) {
    let root = fixture(name);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", jobs, "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(config))
        .args(["--format", "json", "--timeout", "0"])
        .output()
        .unwrap();
    let report = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code().unwrap(), report)
}

#[test]
fn failed_source_retains_independent_findings_and_reports_consumer() {
    for jobs in ["1", "2"] {
        let (exit, report) = check("partial-source", ".no-mistakes.yml", jobs);
        assert_ne!(exit, 0);
        let findings = report["rules"].as_array().unwrap();
        assert!(findings
            .iter()
            .any(|finding| finding["rule"] == "no-empty-or-comments-only-files"));
        assert!(findings
            .iter()
            .any(|finding| finding["rule"] == "nextjs-no-api-routes"));
        let failures = report["incomplete"].as_array().unwrap();
        assert!(
            failures.iter().any(|failure| {
                failure["consumer"] == "forbidden-calls"
                    && failure.to_string().contains("template.js")
            }),
            "{report}"
        );
    }
}

#[test]
fn unsupported_config_retains_filesystem_findings_and_names_property() {
    for jobs in ["1", "2"] {
        let (exit, report) = check("partial-playwright", ".no-mistakes.yml", jobs);
        assert_ne!(exit, 0);
        assert!(report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["rule"] == "no-empty-or-comments-only-files" }));
        assert!(
            report["incomplete"]
                .as_array()
                .unwrap()
                .iter()
                .any(|failure| {
                    failure["consumer"] == "playwright-coverage"
                        && failure.to_string().contains("playwright.config.ts")
                        && failure.to_string().contains("testDir")
                }),
            "{report}"
        );
    }
}

#[test]
fn failed_playwright_flow_config_does_not_report_an_unchecked_suppression_as_unused() {
    let (status, report) = check("partial-playwright-flow", ".no-mistakes.yml", "2");
    assert_ne!(status, 0);
    assert!(
        report["incomplete"]
            .as_array()
            .unwrap()
            .iter()
            .any(|failure| {
                failure["consumer"] == "playwright-test-flow" && failure["property"] == "testDir"
            }),
        "{report}"
    );
    assert!(
        report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|finding| { finding["rule"] != "unused-disable-directive" }),
        "{report}"
    );
}

#[test]
fn unsupported_vitest_include_names_its_config_property_and_line() {
    for jobs in ["1", "2"] {
        let (exit, report) = check("partial-vitest", ".no-mistakes.yml", jobs);
        assert_ne!(exit, 0);
        assert!(report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["rule"] == "no-empty-or-comments-only-files" }));
        let failures = report["incomplete"].as_array().unwrap();
        for consumer in [
            "vitest-project-mapping",
            "vitest-ci-path-coverage",
            "test-no-unmocked-dynamic-imports",
        ] {
            let failure = failures
                .iter()
                .find(|failure| failure["consumer"] == consumer)
                .unwrap_or_else(|| panic!("{report}"));
            assert!(failure["file"]
                .as_str()
                .unwrap()
                .ends_with("vitest.config.ts"));
            assert_eq!(failure["property"], "test.include");
            assert!(failure["message"]
                .as_str()
                .unwrap()
                .contains("vitest.config.ts:1: test.include"));
        }
    }
}

#[test]
fn failures_outside_consumer_scope_do_not_mark_successful_checks_incomplete() {
    for name in ["partial-source", "partial-playwright"] {
        let (_, report) = check(name, "valid.yml", "1");
        assert!(report.get("incomplete").is_none(), "{report}");
    }
}

#[test]
fn disabled_parse_failure_does_not_discard_independent_unique_export_application() {
    let (exit, report) = check("partial-unique", ".no-mistakes.yml", "2");
    assert_ne!(exit, 0);
    assert!(
        report["incomplete"]
            .as_array()
            .unwrap()
            .iter()
            .any(|failure| {
                failure["consumer"] == "unique-exports"
                    && failure["file"]
                        .as_str()
                        .is_some_and(|file| file.ends_with("bad/broken.ts"))
            }),
        "{report}"
    );
    assert!(
        report["codebase"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| { finding["exportName"] == "duplicate" }),
        "{report}"
    );
    assert!(
        !report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| {
                finding["rule"] == "unused-disable-directive"
                    && finding["file"]
                        .as_str()
                        .is_some_and(|file| file.ends_with("bad/valid.ts"))
            }),
        "{report}"
    );
}

#[test]
fn failed_sql_helper_retains_independent_findings() {
    for jobs in ["1", "2"] {
        let (exit, report) = check("sql-helper-prerequisite", ".no-mistakes.yml", jobs);
        assert_ne!(exit, 0);
        assert!(
            report["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|finding| { finding["rule"] == "no-empty-or-comments-only-files" }),
            "{report}"
        );
        assert!(
            report["incomplete"]
                .as_array()
                .unwrap()
                .iter()
                .any(|failure| {
                    failure["consumer"] == "postgres-require-query-annotation"
                        && failure["file"]
                            .as_str()
                            .is_some_and(|file| file.ends_with("helper.ts"))
                }),
            "{report}"
        );
    }
}

#[test]
fn check_json_snapshot_partial_prerequisites() {
    let mut cases = [
        "partial-source",
        "partial-query-callers",
        "partial-entrypoint",
        "partial-playwright",
        "partial-playwright-parse",
        "partial-playwright-selector",
        "partial-vitest-assertions",
        "partial-vitest-exclude",
        "partial-vitest-inherited-excludes",
        "partial-vitest-parity",
        "partial-vitest-projects",
        "partial-vitest-test-object",
        "partial-vitest-partner",
        "partial-vitest",
        "partial-unique",
        "partial-value-flow",
        "coverage-owner-partial",
        "sql-helper-prerequisite",
        "storybook-directive-partial",
    ]
    .map(|name| {
        let root = fixture(name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    })
    .to_vec();
    let root = fixture("partial-vitest-test-object");
    cases.push((
        "partial-vitest-inherited-compliant",
        root.clone(),
        root.join("compliant.yml"),
    ));
    let root = fixture("partial-query-callers");
    cases.push((
        "forwarding-only-direct-sink",
        root.clone(),
        root.join("forwarding-only.yml"),
    ));
    cases.push((
        "forwarding-only-local-callback",
        root.clone(),
        root.join("forwarding-only-callback.yml"),
    ));
    let root = fixture("partial-source");
    cases.push((
        "forbidden-calls-broken-barrel",
        root.clone(),
        root.join("broken-barrel.yml"),
    ));
    let root = fixture("partial-playwright-parse");
    cases.push((
        "playwright-portable-roots",
        root.clone(),
        root.join("portable-roots.yml"),
    ));
    let root = fixture("../playwright/mixed-selection-prerequisites");
    cases.push((
        "mixed-playwright-selection",
        root.clone(),
        root.join(".no-mistakes.yml"),
    ));
    let root = fixture("storybook-directive-partial");
    cases.push((
        "storybook-directive-ignore",
        root.clone(),
        root.join("ignore.yml"),
    ));
    let root = fixture("storybook-partial");
    for (label, config) in [
        ("storybook-source-allowances", "allowances.yml"),
        ("storybook-catalog-allowances", "catalog-allowances.yml"),
    ] {
        cases.push((label, root.clone(), root.join(config)));
    }
    let root = fixture("../test-config/vitest-include-location");
    cases.push((
        "vitest-root-property",
        root,
        fixture("partial-vitest").join("root.yml"),
    ));
    crate::check_json_snapshot::assert_saved_fixture("partial_prerequisites", &cases);
}

#[test]
fn fallback_keeps_forbidden_import() {
    use no_mistakes::check_runner::graph_plan;
    use no_mistakes::codebase::analysis_session::AnalysisSession;
    use no_mistakes::codebase::check_facts::{collect_prepared_check_facts, CheckFactPlan};
    use no_mistakes::codebase::check_outcome::Prerequisite;
    use no_mistakes::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
    use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
    use no_mistakes_core::codebase::rules;
    use std::sync::Arc;

    let root = fixture("partial-export-fallback");
    let config_path = root.join(".no-mistakes.yml");
    let config = no_mistakes::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let session = AnalysisSession::new(None);
    session.enable_partial_checks();
    let reader = root.join("broken.test.mts");
    session.register_check_demand("test-correspondence", [reader.clone()]);
    let visible = VisiblePathSnapshot::new(&root);
    let sources = visible.source_store_for(&root);
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let catalog = Arc::new(TsConfigCatalog::forced(&root, tsconfig.clone(), None));
    let mut plan = CheckFactPlan {
        query_annotation_catalog: Some(catalog.clone()),
        ..Default::default()
    };
    let graph = graph_plan::prepare(
        &root,
        &config,
        graph_plan::PreparedInputs {
            session: &session,
            codebase_config: &Default::default(),
            tsconfig: &tsconfig,
            workspace: None,
            visible_paths: &visible,
            workflow_documents: None,
        },
        rules::try_canonical_graph_plan(&config).unwrap(),
        &mut None,
        &mut plan,
    )
    .unwrap()
    .unwrap();
    let files = visible.paths_for(&root).as_ref().clone();
    let shared = collect_prepared_check_facts(
        &session,
        &root,
        (files.clone(), files),
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    assert!(shared.ts.get(&reader).unwrap().parse_error.is_some());
    // The excluded vendor file blocks the canonical graph. The broken reader
    // leaves only the independent import check eligible for fallback.
    let findings =
        rules::run_check_with_config_and_facts_and_playwright(rules::PreparedRulesCheck {
            session: session.clone(),
            root: &root,
            config_path: Some(&config_path),
            tsconfig_path: None,
            shared: &shared,
            prepared_playwright: None,
            config: &config,
            prepared_graph: Some(&graph),
            prepared_tsconfig: &tsconfig,
            prepared_tsconfig_catalog: &catalog,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
            inferred_roots: None,
            sources: Some(&sources),
        })
        .unwrap();
    assert!(matches!(
        session.check_prerequisite("codebase.canonical-graph"),
        Some(Prerequisite::Failed(_))
    ));
    assert!(session.check_failures().iter().any(|failure| {
        failure.consumer == "test-correspondence" && failure.file.as_ref() == Some(&reader)
    }));
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule == "forbidden-dependencies"
                && finding.file == "entry.mts"
                && finding.target.as_deref() == Some("private.mts")),
        "{findings:?} {:?}",
        session.check_failures()
    );
    assert!(session.check_consumer_ready("forbidden-dependencies"));
}
