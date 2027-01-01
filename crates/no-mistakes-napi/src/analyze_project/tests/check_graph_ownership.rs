use super::*;

#[test]
fn repeated_check_only_reports_share_the_prepared_canonical_graph() {
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": fixture_root("test-no-unmocked-dynamic-imports"),
            "config": ".no-mistakes-combined.yml",
            "reports": [{"type": "check"}, {"type": "check"}]
        })
        .to_string(),
    )
    .unwrap();
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    let first = report_value(&run_report(&options.reports[0], &options, &context).unwrap());
    let second = report_value(&run_report(&options.reports[1], &options, &context).unwrap());
    assert_eq!(first, second);
    assert_eq!(context.graph_build_count(), 1);
}

#[test]
fn repeated_partial_checks_share_the_complete_import_projection() {
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": fixture_root("foreign-receiver-work-budget"),
            "config": "import-mixed-config.yml",
            "reports": [{"type": "check"}, {"type": "check"}]
        })
        .to_string(),
    )
    .unwrap();
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    let first = report_value(&run_report(&options.reports[0], &options, &context).unwrap());
    let second = report_value(&run_report(&options.reports[1], &options, &context).unwrap());
    assert_eq!(first, second);
    assert!(!first["incomplete"].as_array().unwrap().is_empty());
    assert!(!first["rules"].as_array().unwrap().is_empty());
    assert_eq!(context.graph_build_count(), 1);
}

#[test]
fn caller_owned_check_and_role_projection_share_parses_with_distinct_graphs() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-no-live-repository-scan/caller-roots/imported-config-unstub"),
    );
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "reports": [
                {"type": "dependents", "files": ["settings.ts"], "relationships": ["import"], "depth": 3},
                {"type": "check"},
                {"type": "check"}
            ]
        }).to_string(),
    ).unwrap();
    no_mistakes::ast::begin_parse_count(&root);
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    let results: Vec<Value> = options
        .reports
        .iter()
        .map(|request| report_value(&run_report(request, &options, &context).unwrap()))
        .collect();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    assert!(results[0]["files"].as_array().unwrap().is_empty());
    assert_eq!(results[1], results[2]);
    assert_eq!(results[1]["advisories"][0]["file"], "src/list.ts");
    assert_eq!(results[1]["advisories"][0]["line"], 4);
    assert_eq!(context.graph_build_count(), 2);
    for file in [
        "qa.runner.ts",
        "settings.ts",
        "setup.ts",
        "src/config-client.ts",
        "src/list.ts",
        "tests/t.test.ts",
    ] {
        assert_eq!(
            counts.get(&root.join(file)),
            Some(&1),
            "{file}: {counts:#?}"
        );
    }
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

#[test]
fn caller_owned_check_preserves_ordinary_config_diagnostics() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-no-live-repository-scan/caller-roots/projection-config-diagnostics"),
    );
    for (kind, file, explicit) in [
        ("dependents", "settings.ts", false),
        ("dependencies", "src/list.ts", false),
        ("dependencies", "src/config-client.ts", false),
        ("dependents", "qa.runner.ts", true),
    ] {
        let report =
            json!({"type": kind, "files": [file], "relationships": ["import"], "depth": 3});
        let before = prepared_projection_results(&root, vec![report.clone()]);
        let after = prepared_projection_results(&root, vec![report, json!({"type": "check"})]);
        assert_eq!(before[0], after[0], "{kind}: {file}");
        let expected = if explicit {
            vec![json!("qa.runner.ts")]
        } else {
            vec![]
        };
        assert_eq!(
            before[0]["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["file"].clone())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(after[1]["advisories"][0]["file"], "src/list.ts");
    }
    for report in [
        json!({"type": "dependents", "files": [{"file": "settings.ts", "symbol": "resetPolicy"}], "relationships": ["import"], "depth": 3}),
        json!({"type": "dependents", "files": ["settings.ts"], "includeSymbols": true, "relationships": ["import"], "depth": 3}),
    ] {
        let before = prepared_projection_results(&root, vec![report.clone()]);
        let after = prepared_projection_results(&root, vec![report, json!({"type": "check"})]);
        assert_eq!(before[0], after[0]);
        assert!(before[0]["files"].as_array().unwrap().is_empty());
    }
}

fn prepared_projection_results(root: &std::path::Path, reports: Vec<Value>) -> Vec<Value> {
    configured_projection_results(root, ".no-mistakes.yml", reports)
}

fn configured_projection_results(
    root: &std::path::Path,
    config: &str,
    reports: Vec<Value>,
) -> Vec<Value> {
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({"root": root, "config": config, "reports": reports}).to_string(),
    )
    .unwrap();
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    options
        .reports
        .iter()
        .map(|request| report_value(&run_report(request, &options, &context).unwrap()))
        .collect()
}

#[test]
fn partial_graph_preserves_rust_correspondence_with_imports() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/unconstructed-error-class/shared-correspondence");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path();
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": root,
            "config": "mixed-correspondence.yml",
            "reports": [{"type": "check"}]
        })
        .to_string(),
    )
    .unwrap();
    let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
    let report = report_value(&run_report(&options.reports[0], &options, &context).unwrap());
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings[0]["rule"], "forbidden-dependencies");
    assert!(findings.iter().any(|finding| {
        finding["rule"] == "test-correspondence" && finding["file"] == "src/lib.rs"
    }));
    assert_eq!(context.graph_build_count(), 1);
}

#[test]
fn check_exclusion_preserves_effects() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/unconstructed-error-class/shared-effects");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let effects = json!({"type": "effects", "kind": "postgres", "entry": "entry.ts"});
    let alone = prepared_projection_results(fixture.path(), vec![effects.clone()]);
    let mixed =
        prepared_projection_results(fixture.path(), vec![json!({"type": "check"}), effects]);
    assert_eq!(mixed[1], alone[0]);
    assert_eq!(
        mixed[0]["incomplete"][0]["consumer"],
        "unconstructed-error-class"
    );
}

#[test]
fn test_correspondence_check_preserves_go_dependents() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/go-package-tests/fixture");
    let mut files = vec!["cart/totals.go".to_owned()];
    for package in [
        "api", "cart", "clock", "cmd/shop", "coupon", "forms", "price", "scripts",
    ] {
        for file in std::fs::read_dir(root.join(package)).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            files.push(format!("{package}/{name}"));
        }
    }
    let mut reports: Vec<_> = files
        .iter()
        .map(|file| json!({"type": "dependents", "files": [file]}))
        .collect();
    let config = "correspondence.yml";
    let alone = configured_projection_results(&root, config, reports.clone());
    assert!(alone[0].to_string().contains("cart/discount_test.go"));
    reports.push(json!({"type": "check"}));
    let mixed = configured_projection_results(&root, config, reports);
    for (index, file) in files.iter().enumerate() {
        assert_eq!(mixed[index], alone[index], "{file}");
    }
}

#[test]
fn check_exclusions_preserve_call_sites_and_caller_facts() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/value-flow-exclude/fixture");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let calls = json!({"type": "callSites", "file": "target.mts", "exportName": "run"});
    let alone = prepared_projection_results(fixture.path(), vec![calls.clone()]);
    assert_eq!(alone[0]["callSites"].as_array().unwrap().len(), 1);
    let mixed = prepared_projection_results(fixture.path(), vec![json!({"type": "check"}), calls]);
    assert_eq!(mixed[1], alone[0]);
    assert_eq!(
        mixed[0]["incomplete"][0]["consumer"],
        "unconstructed-error-class"
    );
}

#[test]
fn check_and_call_sites_seed_the_shared_graph_from_check_facts() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/value-flow-exclude/fixture");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let options = parse_options::<AnalyzeProjectOptions>(
        &json!({
            "root": fixture.path(),
            "config": ".no-mistakes.yml",
            "reports": [
                {"type": "check"},
                {"type": "callSites", "file": "target.mts", "exportName": "run"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let (context, work) = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(observer.clone());
        let context = context::AnalyzeProjectContext::prepare(&options).unwrap();
        (context, observer.snapshot().work)
    };
    let results: Vec<Value> = options
        .reports
        .iter()
        .map(|request| report_value(&run_report(request, &options, &context).unwrap()))
        .collect();
    assert_eq!(
        work["graph.check_seed_builds"], 1,
        "the canonical graph must be built from check facts before any ordinary projection shares its key: {work:#?}"
    );
    assert_eq!(
        results[1]["callSites"].as_array().unwrap().len(),
        1,
        "{results:#?}"
    );
    assert_eq!(context.graph_build_count(), 1);
}
