fn generated_root(case: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/generated-sources")
            .join(case),
    )
}

#[test]
fn generated_sources_default_boundary() {
    let root = generated_root("boundary");
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(
        "forbidden_dependencies_generated_source",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn generated_sources_python_declaration_and_marker() {
    let root = generated_root("python");
    for file in ["model.py", "label.py"] {
        let output = run(&[
            "dead-exports",
            file,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let report = json(&output);
        assert_eq!(report["generated"], true, "{report}");
        let results = report["results"].as_array().unwrap();
        assert_eq!(results.len(), 1, "{report}");
        assert_eq!(results[0]["generated"], true, "{report}");
    }
}

#[test]
fn generated_sources_deleted_glob_input() {
    let root = generated_root("deleted");
    for runner in ["vitest", "jest"] {
        let output = run(&[
            "tests",
            "plan",
            runner,
            "--root",
            root.to_str().unwrap(),
            "--diff",
            root.join("delete.diff").to_str().unwrap(),
            "--format",
            "json",
        ]);
        let plan = json(&output);
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{runner} {plan}");
        assert_eq!(tests[0]["test_file"], "view.test.ts");
        assert_eq!(
            tests[0]["reasons"][0]["path"],
            serde_json::json!(["spec/old.json", "model.ts", "view.ts", "view.test.ts"])
        );
    }
}

#[test]
fn generated_sources_warn_per_unmatched_pattern() {
    let root = generated_root("warnings");
    let output = run(&[
        "dependents",
        "schema.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    assert_eq!(json(&output)["files"][0]["path"], "gen/model.ts");
    let stderr = String::from_utf8(output.stderr).unwrap();
    let warnings: Vec<_> = stderr
        .lines()
        .filter(|line| line.contains("generatedSources["))
        .collect();
    assert_eq!(warnings.len(), 3, "{stderr}");
    assert!(warnings[0].contains("generatedSources[0] (catalog).inputs[1] pattern `typo.json`"));
    assert!(warnings[1].contains("generatedSources[0] (catalog).outputs[0] pattern `gen`"));
    assert!(warnings[2].contains("generatedSources[1].outputs[0] pattern `missing.ts`"));
}

#[test]
fn generated_sources_gitignored_outputs_cli_end_to_end() {
    let fixture = no_mistakes_core::test_support::materialize_gitignore_fixture(
        "generated-sources-gitignored",
    );
    no_mistakes_core::test_support::git_init(fixture.path());
    no_mistakes_core::test_support::git_add_all(fixture.path());
    let root = fixture.path().to_str().unwrap();

    let ok_resolve = run(&[
        "resolve-check",
        "src/user-service.ts",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert!(ok_resolve.status.success(), "{ok_resolve:?}");
    let ok_json = json(&ok_resolve);
    assert_eq!(ok_json["allResolve"], true, "{ok_json}");

    let bad_resolve = run(&[
        "resolve-check",
        "src/near-misses.ts",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert_eq!(bad_resolve.status.code(), Some(1));
    let bad_json = json(&bad_resolve);
    assert_eq!(bad_json["allResolve"], false, "{bad_json}");
    assert_eq!(
        bad_json["unresolved"],
        serde_json::json!(["@/other/routeTree.gen", "./typo.js", "./missing", "target"])
    );

    let deps = run(&[
        "dependents",
        "src/queries/user.graphql",
        "--root",
        root,
        "--format",
        "json",
    ]);
    assert!(deps.status.success(), "{deps:?}");
    let deps_json = json(&deps);
    let paths: Vec<&str> = deps_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert!(paths.contains(&"src/user-service.ts"), "{deps_json}");
    assert!(paths.contains(&"src/user-service.test.ts"), "{deps_json}");
    assert!(!paths.contains(&"src/near-misses.ts"), "{deps_json}");
    let stderr = String::from_utf8(deps.stderr).unwrap();
    let warnings: Vec<_> = stderr
        .lines()
        .filter(|line| line.contains("generatedSources["))
        .collect();
    assert_eq!(warnings.len(), 1, "{stderr}");
    assert!(
        warnings[0].contains(
            "generatedSources[5] (unused-gen).outputs[0] pattern `src/never-imported/**`"
        ),
        "{stderr}"
    );

    let vitest = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root,
        "--changed-file",
        "src/queries/user.graphql",
        "--format",
        "json",
    ]);
    assert!(vitest.status.success(), "{vitest:?}");
    let vitest_json = json(&vitest);
    let vitest_tests: Vec<&str> = vitest_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["test_file"].as_str())
        .collect();
    assert_eq!(vitest_tests, ["src/user-service.test.ts"], "{vitest_json}");

    let deleted = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root,
        "--diff",
        fixture.path().join("delete-query.diff").to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(deleted.status.success(), "{deleted:?}");
    let deleted_json = json(&deleted);
    let deleted_tests: Vec<&str> = deleted_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["test_file"].as_str())
        .collect();
    assert_eq!(
        deleted_tests,
        ["src/user-service.test.ts"],
        "{deleted_json}"
    );

    let playwright = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "src/routes/about.tsx",
        "--format",
        "json",
    ]);
    assert!(playwright.status.success(), "{playwright:?}");
    let pw_json = json(&playwright);
    let pw_tests: Vec<&str> = pw_json["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["test_file"].as_str())
        .collect();
    assert_eq!(pw_tests, ["e2e/router.spec.ts"], "{pw_json}");
}

#[test]
fn resolve_check_tolerates_invalid_default_config_with_warning() {
    let root = generated_root("invalid-config");
    let output = run(&[
        "resolve-check",
        "index.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report = json(&output);
    assert_eq!(report["allResolve"], true, "{report}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("warning: ignoring invalid .no-mistakes.yml")
            && stderr.contains("generatedSources[0].inputs must list at least one"),
        "{stderr}"
    );
}

#[test]
fn generated_sources_gitignored_boundary_reports_forbidden_dependency() {
    let fixture = no_mistakes_core::test_support::materialize_gitignore_fixture(
        "generated-sources-gitignored-boundary",
    );
    no_mistakes_core::test_support::git_init(fixture.path());
    no_mistakes_core::test_support::git_add_all(fixture.path());
    let output = run(&[
        "check",
        "--root",
        fixture.path().to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = json(&output);
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{report}");
    assert_eq!(rules[0]["rule"], "forbidden-dependencies");
    assert_eq!(rules[0]["file"], "view.ts");
    assert_eq!(rules[0]["target"], "schema.json");
    assert_eq!(rules[0]["import"], "generated-source");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("generatedSources["), "{stderr}");
}
