use serde_json::json;
use std::path::PathBuf;

fn generated_fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/generated-sources")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn generated_sources_napi_parity() {
    let openapi = generated_fixture("openapi");
    let deps_out = crate::codebase::dependents_json_impl(crate::options::test_json_arg(
        json!({
            "root": openapi,
            "files": ["api.yaml"],
        })
        .to_string(),
    ))
    .unwrap();
    let deps: serde_json::Value = serde_json::from_str(&deps_out).unwrap();
    let paths: Vec<&str> = deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(paths.contains(&"client.d.ts"), "{deps}");
    assert!(paths.contains(&"menu.test.ts"), "{deps}");

    let plan_out = crate::cli_parity::tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": openapi,
            "framework": "vitest",
            "changedFiles": ["api.yaml"],
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&plan_out).unwrap();
    assert!(
        plan["unaccounted_changed_files"].is_null(),
        "expected no unaccounted changed files: {plan}"
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert!(
        plan["fallback_reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("Selected 1 of 1 test")),
        "{plan}"
    );

    let protobuf = generated_fixture("protobuf");
    let dead_out = crate::queries::dead_exports_json_impl(crate::options::test_json_arg(
        json!({
            "root": protobuf,
            "file": "gen/cup_pb.ts",
        })
        .to_string(),
    ))
    .unwrap();
    let dead: serde_json::Value = serde_json::from_str(&dead_out).unwrap();
    assert_eq!(dead["generated"], true);
    assert_eq!(dead["anyDead"], true);
    for row in dead["results"].as_array().unwrap() {
        assert_eq!(row["generated"], true, "{row}");
    }
}

#[test]
fn gitignored_generated_sources_napi_parity() {
    let fixture =
        no_mistakes::test_support::materialize_gitignore_fixture("generated-sources-gitignored");
    no_mistakes::test_support::git_init(fixture.path());
    no_mistakes::test_support::git_add_all(fixture.path());
    let root = fixture.path().to_string_lossy().into_owned();

    let service_out = crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "file": "src/user-service.ts" }).to_string(),
    ))
    .unwrap();
    let service: serde_json::Value = serde_json::from_str(&service_out).unwrap();
    assert_eq!(service["allResolve"], true, "{service}");
    assert_eq!(service["imports"].as_array().unwrap().len(), 5, "{service}");
    for row in service["imports"].as_array().unwrap() {
        assert_eq!(row["status"], "ignored", "{row}");
    }

    let near_out = crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "file": "src/near-misses.ts" }).to_string(),
    ))
    .unwrap();
    let near: serde_json::Value = serde_json::from_str(&near_out).unwrap();
    assert_eq!(near["allResolve"], false, "{near}");
    assert_eq!(
        near["unresolved"],
        json!(["@/other/routeTree.gen", "./typo.js", "./missing", "target"])
    );

    let batch_out = crate::analyze_project::analyze_project_json_impl(
        crate::options::test_json_arg(
            json!({
                "root": root,
                "reports": [
                    { "type": "resolveCheck", "file": "src/user-service.ts" },
                    { "id": "closure", "type": "dependencies", "files": ["src/user-service.test.ts"], "relationships": ["import"] },
                    { "type": "resolveCheckDependencies", "dependencyReportIds": ["closure"] }
                ]
            })
            .to_string(),
        ),
    )
    .unwrap();
    let batch: serde_json::Value = serde_json::from_str(&batch_out).unwrap();
    let reports = batch["reports"].as_array().unwrap();
    assert_eq!(reports[0]["result"], service, "{batch}");
    assert_eq!(reports[2]["result"]["allResolve"], true, "{batch}");

    let deps_out = crate::codebase::dependents_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "files": ["src/queries/user.graphql"] }).to_string(),
    ))
    .unwrap();
    let deps: serde_json::Value = serde_json::from_str(&deps_out).unwrap();
    let dep_paths: Vec<&str> = deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(dep_paths.contains(&"src/user-service.ts"), "{deps}");
    assert!(dep_paths.contains(&"src/user-service.test.ts"), "{deps}");
    assert!(!dep_paths.contains(&"src/near-misses.ts"), "{deps}");

    let vitest_out = crate::cli_parity::tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "framework": "vitest",
            "changedFiles": ["src/queries/user.graphql"],
        })
        .to_string(),
    ))
    .unwrap();
    let vitest: serde_json::Value = serde_json::from_str(&vitest_out).unwrap();
    assert!(
        vitest["unaccounted_changed_files"].is_null(),
        "expected no unaccounted changed files: {vitest}"
    );
    let vitest_files: Vec<&str> = vitest["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["test_file"].as_str())
        .collect();
    assert_eq!(vitest_files, ["src/user-service.test.ts"], "{vitest}");

    let pw_out = crate::cli_parity::tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "framework": "playwright",
            "changedFiles": ["src/routes/about.tsx"],
        })
        .to_string(),
    ))
    .unwrap();
    let pw: serde_json::Value = serde_json::from_str(&pw_out).unwrap();
    let pw_files: Vec<&str> = pw["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["test_file"].as_str())
        .collect();
    assert_eq!(pw_files, ["e2e/router.spec.ts"], "{pw}");
}

#[test]
fn resolve_check_napi_tolerates_invalid_default_config_and_rejects_explicit() {
    let invalid = generated_fixture("invalid-config");
    let out = crate::queries::resolve_check_json_impl(crate::options::test_json_arg(
        json!({ "root": invalid, "file": "index.ts" }).to_string(),
    ))
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["allResolve"], true, "{report}");

    let explicit_cfg = PathBuf::from(&invalid).join(".no-mistakes.yml");
    let err = crate::queries::resolve_check_json_impl_with_config(
        crate::options::test_json_arg(json!({ "root": invalid, "file": "index.ts" }).to_string()),
        Some(explicit_cfg.as_path()),
    )
    .unwrap_err();
    assert!(
        err.reason
            .contains("generatedSources[0].inputs must list at least one"),
        "{}",
        err.reason
    );
}
