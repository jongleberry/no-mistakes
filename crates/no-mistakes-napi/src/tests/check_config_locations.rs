use super::*;

type ConfigLoadingCase = (
    &'static str,
    fn(serde_json::Value) -> napi::Result<String>,
    serde_json::Value,
);

fn root(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/no-mistakes-config/fixture")
            .join(name),
    )
}

fn options(root: &std::path::Path, config: &str) -> serde_json::Value {
    json!({"root": root, "config": root.join(config)})
}

fn check(input: serde_json::Value) -> serde_json::Value {
    serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(input.to_string())).unwrap(),
    )
    .unwrap()
}

#[test]
fn legacy_guardrails_config_rejects_check_and_project_analysis() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/legacy-guardrails/fixture");
    for (directory, file) in [
        ("yaml", ".guardrailsrc.yaml"),
        ("yml", ".guardrailsrc.yml"),
        ("json", ".guardrailsrc.json"),
        ("jsonc", ".guardrailsrc.jsonc"),
    ] {
        let root = no_mistakes::codebase::ts_resolver::normalize_path(&base.join(directory));
        let input = json!({"root": root});
        let error = check_json_impl(crate::options::test_json_arg(input.to_string()))
            .unwrap_err()
            .to_string();
        assert!(error.contains(file), "{directory}: {error}");
        assert!(error.contains("no longer read"), "{directory}: {error}");
        assert!(
            error.contains("move its settings to .no-mistakes.yml"),
            "{directory}: {error}"
        );
    }

    let root = no_mistakes::codebase::ts_resolver::normalize_path(&base.join("yaml"));
    let input = json!({"root": root, "reports": [{"type": "check"}]});
    let error = crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        input.to_string(),
    ))
    .unwrap_err()
    .to_string();
    assert!(error.contains(".guardrailsrc.yaml"), "{error}");
    assert!(error.contains("no longer read"), "{error}");
}

#[test]
fn legacy_guardrails_config_rejects_config_loading_node_functions() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/config-v2/legacy-guardrails/fixture/query"),
    );
    let input = |fields: serde_json::Value| {
        let mut fields = fields;
        fields["root"] = json!(root);
        fields
    };
    let cases: Vec<ConfigLoadingCase> = vec![
        (
            "postgresLockInventory",
            postgres_lock_inventory_json_impl,
            input(json!({})),
        ),
        (
            "dependents",
            dependents_json_impl,
            input(json!({"files": ["src/b.ts"], "relationships": ["import"]})),
        ),
        (
            "symbols",
            symbols_json_impl,
            input(json!({"files": ["src/a.ts"]})),
        ),
        (
            "importUsages",
            import_usages_json_impl,
            input(json!({"files": ["src/a.ts"]})),
        ),
        (
            "importers",
            crate::queries::importers_json_impl,
            input(json!({"file": "src/b.ts"})),
        ),
        (
            "exportsOf",
            crate::queries::exports_of_json_impl,
            input(json!({"file": "src/b.ts"})),
        ),
        (
            "deadExports",
            crate::queries::dead_exports_json_impl,
            input(json!({"file": "src/b.ts"})),
        ),
        (
            "callSites",
            crate::queries::call_sites_json_impl,
            input(json!({"file": "src/b.ts", "exportName": "value"})),
        ),
        (
            "staticCallProperties",
            crate::queries::static_call_properties::static_call_properties_json_impl,
            input(json!({
                "files": ["src/registry.ts"],
                "callees": [{"name": "register"}],
                "properties": ["key"]
            })),
        ),
        (
            "stringLiterals",
            crate::queries::string_literals::string_literals_json_impl,
            input(json!({"files": ["src/a.ts"]})),
        ),
        (
            "sqlRelations",
            crate::queries::sql_relations::sql_relations_json_impl,
            input(json!({"files": ["src/a.ts"], "importSpecifier": "sql"})),
        ),
        (
            "resolveCheck",
            crate::queries::resolve_check_json_impl,
            input(json!({"file": "src/a.ts"})),
        ),
        ("fetches", fetches_json_impl, input(json!({}))),
        ("flow", flow_json_impl, input(json!({"target": "src/a.ts"}))),
        (
            "playwrightCheck",
            playwright_check_json_impl,
            input(json!({})),
        ),
        ("reactAnalyze", react_analyze_json_impl, input(json!({}))),
        ("reactCheck", react_check_json_impl, input(json!({}))),
        (
            "reactUsages",
            react_usages_json_impl,
            input(json!({"target": "src/component.tsx"})),
        ),
        ("queueCheck", queue_check_json_impl, input(json!({}))),
        ("serverRoutes", server_routes_json_impl, input(json!({}))),
        (
            "infraResourceRefs",
            crate::infra_swift::infra_resource_refs_json_impl,
            input(json!({"address": "null_resource.probe"})),
        ),
        (
            "analyzeDynamodb",
            analyze_dynamodb_json_impl,
            input(json!({})),
        ),
        (
            "swiftImporters",
            crate::infra_swift::swift_importers_json_impl,
            input(json!({"file": "src/player.swift"})),
        ),
        ("check", check_json_impl, input(json!({}))),
        ("resolveConfig", resolve_config_json_impl, input(json!({}))),
        (
            "testsPlan",
            tests_plan_json_impl,
            input(json!({"framework": "jest", "changedFiles": ["src/a.ts"]})),
        ),
        (
            "ciImpact",
            ci_impact_json_impl,
            input(json!({"files": ["src/a.ts"]})),
        ),
        (
            "impactedChecks",
            impacted_checks_json_impl,
            input(json!({"changedFiles": ["src/a.ts"]})),
        ),
        (
            "dataPw",
            data_pw_json_impl,
            input(json!({"value": "legacy-probe"})),
        ),
        (
            "effects",
            effects_json_impl,
            input(json!({"kind": "example", "entry": "src/a.ts"})),
        ),
        (
            "rscCallers",
            rsc_callers_json_impl,
            input(json!({"component": "src/component.tsx"})),
        ),
        (
            "registryExtension",
            registry_extension_json_impl,
            input(json!({"registryFile": "src/registry.ts"})),
        ),
    ];
    for (name, function, input) in cases {
        let error = function(input).unwrap_err().to_string();
        assert!(error.contains(".guardrailsrc.yml"), "{name}: {error}");
        assert!(error.contains("no longer read"), "{name}: {error}");
    }

    let explicit = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/legacy-guardrails/fixture/explicit");
    for config_name in [".guardrailsrc.yml", "guardrailsrc.yml"] {
        let config_path = explicit.join(config_name);
        let explicit_cases: Vec<ConfigLoadingCase> = vec![
            ("check", check_json_impl, input(json!({}))),
            (
                "analyzeProject",
                crate::analyze_project::analyze_project_json_impl,
                input(json!({"reports": [{"type": "check"}]})),
            ),
            ("reactAnalyze", react_analyze_json_impl, input(json!({}))),
            ("reactCheck", react_check_json_impl, input(json!({}))),
            (
                "reactUsages",
                react_usages_json_impl,
                input(json!({"target": "src/component.tsx"})),
            ),
        ];
        for (name, function, mut input) in explicit_cases {
            input["config"] = json!(config_path);
            let error = function(input).unwrap_err().to_string();
            assert!(error.contains(config_name), "{name}: {error}");
            assert!(error.contains("no longer read"), "{name}: {error}");
        }
    }

    let error = changes_diff_json_impl(json!({
        "baseRoot": root,
        "headRoot": root,
    }))
    .unwrap_err()
    .to_string();
    assert!(error.contains(".guardrailsrc.yml"), "changesDiff: {error}");
}

#[test]
fn config_fragments_count_as_modern_configuration_for_node_functions() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/config-v2/legacy-guardrails/fixture/fragments"),
    );
    let input = |fields: serde_json::Value| {
        let mut fields = fields;
        fields["root"] = json!(root);
        fields
    };
    let cases: Vec<ConfigLoadingCase> = vec![
        ("check", check_json_impl, input(json!({}))),
        ("resolveConfig", resolve_config_json_impl, input(json!({}))),
        (
            "dependents",
            dependents_json_impl,
            input(json!({"files": ["src/b.ts"], "relationships": ["import"]})),
        ),
        ("reactAnalyze", react_analyze_json_impl, input(json!({}))),
        ("reactCheck", react_check_json_impl, input(json!({}))),
        (
            "reactUsages",
            react_usages_json_impl,
            input(json!({"target": "src/component.tsx"})),
        ),
        (
            "analyzeProject",
            crate::analyze_project::analyze_project_json_impl,
            input(json!({"reports": [{"type": "check"}]})),
        ),
    ];
    for (name, function, input) in cases {
        assert!(
            function(input).is_ok(),
            "{name} rejected fragment configuration"
        );
    }
}

#[test]
fn empty_or_baseline_only_config_directories_reject_legacy_files_for_node_functions() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/legacy-guardrails/fixture");
    for directory in ["empty-config-dir", "baseline-only"] {
        let root = no_mistakes::codebase::ts_resolver::normalize_path(&base.join(directory));
        for (name, function) in [
            (
                "check",
                check_json_impl as fn(serde_json::Value) -> napi::Result<String>,
            ),
            ("resolveConfig", resolve_config_json_impl),
            ("reactCheck", react_check_json_impl),
        ] {
            let error = function(json!({"root": root})).unwrap_err().to_string();
            assert!(
                error.contains(".guardrailsrc.yml"),
                "{directory} {name}: {error}"
            );
            assert!(
                error.contains("no longer read"),
                "{directory} {name}: {error}"
            );
        }
    }
}

#[test]
fn config_locations_check_and_project_keep_authored_entries_and_rule_names() {
    for (name, file, lines) in [
        ("locations", ".no-mistakes.yml", vec![4, 11, 12, 17, 19]),
        (
            "locations-shapes",
            ".no-mistakes.yml",
            vec![2, 4, 5, 7, 10, 13, 19, 25, 26],
        ),
        ("locations-targeted", ".no-mistakes.yml", vec![8]),
        ("locations-custom", "policy.yml", vec![7]),
        ("locations-json", "policy.json", vec![8]),
        ("locations-jsonc", "policy.jsonc", vec![10, 12]),
        ("locations-suppression", ".no-mistakes.yml", vec![9]),
    ] {
        let root = root(name);
        let mut input = options(&root, file);
        let report = check(input.clone());
        let findings = report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), lines.len(), "{name}: {report}");
        assert!(
            findings.iter().all(|finding| {
                finding["rule"] == "no-mistakes-config" && finding["file"] == file
            }),
            "{name}: {report}"
        );
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding["line"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            lines,
            "{name}: {report}",
        );
        for finding in findings {
            let message = finding["message"].as_str().unwrap();
            if message.starts_with("rules[") {
                assert!(
                    message.contains(" (unique-exports)")
                        || message.contains(" (forbidden-dependencies)"),
                    "{name}: {message}"
                );
            }
        }
        input["reports"] = json!([{"type": "check"}]);
        let project: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                input.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(project["reports"][0]["result"], report, "{name}");
    }
}

#[test]
fn config_locations_suppression_audit_keeps_the_other_entry_visible() {
    let root = root("locations-suppression");
    let mut input = options(&root, ".no-mistakes.yml");
    let baseline = check(input.clone());
    input["includeSuppressed"] = json!(true);
    let audit = check(input);
    assert_eq!(audit["rules"], baseline["rules"]);
    let suppressed = audit["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1, "{audit}");
    assert_eq!(suppressed[0]["line"], 8);
    assert_eq!(suppressed[0]["directive"]["line"], 7);
    assert_eq!(suppressed[0]["directive"]["kind"], "nextLine");
}

#[test]
fn config_locations_fatal_globs_keep_the_same_public_check_and_project_context() {
    for (name, line, field) in [
        (
            "locations-invalid-exclude",
            8,
            "rules[1] (unique-exports).exclude[1]",
        ),
        (
            "locations-invalid-include",
            11,
            "rules[2] (forbidden-dependencies).include[1]",
        ),
        (
            "locations-invalid-project",
            5,
            "projects.app.with[brackets].include[1]",
        ),
    ] {
        let root = root(name);
        let mut input = options(&root, ".no-mistakes.yml");
        let expected = format!(".no-mistakes.yml:{line}: {field}: contains invalid glob `[bad`");
        let error = check_json_impl(crate::options::test_json_arg(input.to_string()))
            .unwrap_err()
            .to_string();
        assert!(error.contains(&expected), "{name}: {error}");
        input["reports"] = json!([{"type": "check"}]);
        let error = crate::analyze_project::analyze_project_json_impl(
            crate::options::test_json_arg(input.to_string()),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(&expected), "{name}: {error}");
    }
}
