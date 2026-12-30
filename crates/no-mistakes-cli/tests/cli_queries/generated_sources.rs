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
