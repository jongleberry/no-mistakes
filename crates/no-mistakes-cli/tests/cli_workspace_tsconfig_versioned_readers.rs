use super::{cli_command, run_json, PathBuf};

#[test]
fn workspace_types_versions_transitive_symbol_change_reaches_only_a_possible_declaration_reader() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../no-mistakes/fixtures/workspaces");
    let impact = |name: &str| {
        run_json(
            cli_command()
                .args([
                    "tests",
                    "impact",
                    "--symbols",
                    "modules/reef/core.ts#Tag",
                    "--root",
                ])
                .arg(fixtures.join(name))
                .arg("--json"),
        )
    };
    let report = impact("types-versions-transitive");
    let selected = report["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{report}");
    assert_eq!(selected[0]["test_file"], "reader.test.ts");
    assert_eq!(report["warnings"][0]["type"], "unknown-types-version");

    // Removing the version map leaves the re-export in the tree, but the
    // workspace import now points only at the legacy declaration.
    let control = impact("types-versions-transitive-control");
    assert_eq!(control["selected_tests"], serde_json::json!([]));
    assert_eq!(control["warnings"], serde_json::json!([]));
}

#[test]
fn nested_compiler_selects_only_its_own_readers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/workspaces/types-versions-local");
    for (file, reader) in [
        (
            "modules/lark/modern/index.d.ts",
            "modules/wren/nest/src/gold.test.ts",
        ),
        ("modules/lark/index.d.ts", "modules/wren/blue.test.ts"),
    ] {
        let report = run_json(
            cli_command()
                .args(["dead-exports", file, "--json", "--root"])
                .arg(&root),
        );
        assert_eq!(report["anyDead"], false, "{report}");
        assert_eq!(report["partial"], false, "{report}");
        let plan = super::vitest_plan_for_change(&root, file);
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan}"
        );
        assert_eq!(plan["selected_tests"][0]["test_file"], reader);
    }
}

#[test]
fn unconfirmed_declarations_warn_outside_text_results() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/workspaces/types-versions-unknown");
    let reader = "reader.test.ts";
    let file = "modules/reef/index.d.ts";
    let check = |args: &[&str], format: &str| {
        let output = cli_command()
            .args(args)
            .args(["--format", format, "--root"])
            .arg(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{args:?} {format}: {stderr}");
        assert_eq!(
            stderr
                .lines()
                .filter(|line| line.contains(reader) && line.contains("typesVersions"))
                .count(),
            1,
            "{args:?} {format}: {stderr}"
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains("typesVersions"), "{stdout}");
        stdout
    };
    for format in ["human", "md", "paths"] {
        check(&["dependencies", reader], format);
        check(&["dependents", file], format);
    }
    assert_eq!(check(&["importers", file], "paths"), "runtime.ts\n");
    for command in ["dead-exports", "exports-of"] {
        assert_eq!(check(&[command, file], "paths"), "");
    }
    assert_eq!(check(&["resolve-check", reader], "paths"), "");
    check(&["resolve-check", reader, "alias/local.test.ts"], "paths");
    for format in ["paths", "commands"] {
        check(&["tests", "plan", "vitest", "--changed-file", file], format);
    }
    check(
        &[
            "tests",
            "impact",
            "--symbols",
            "modules/reef/index.d.ts#Tag",
        ],
        "paths",
    );
}

#[test]
fn versioned_conditions_follow_consuming_compiler() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/workspaces/versioned-conditions");
    let dependencies = |reader: &str| {
        run_json(
            cli_command()
                .args(["dependencies", reader, "--depth", "1", "--json", "--root"])
                .arg(&root),
        )
    };
    for (version, local) in [("modern", "new"), ("legacy", "old")] {
        let report = dependencies(&format!("{version}/main.test.ts"));
        assert_eq!(
            super::paths(&report),
            [
                format!("{local}.d.ts"),
                "ordered.d.ts".to_owned(),
                "packages/reef/index.js".to_owned(),
                format!("packages/reef/{version}.d.ts"),
                format!("packages/reef/{version}/sub.d.ts"),
            ]
        );
        assert_eq!(report["diagnostics"], serde_json::json!([]));
    }
    let report = dependencies("main.test.ts");
    assert_eq!(
        super::paths(&report),
        ["ordered.d.ts", "packages/reef/index.js"],
        "{report}"
    );
    assert_eq!(
        report["diagnostics"].as_array().unwrap().len(),
        3,
        "{report}"
    );
    for file in [
        "packages/reef/modern.d.ts",
        "packages/reef/legacy.d.ts",
        "packages/reef/modern/sub.d.ts",
        "packages/reef/legacy/sub.d.ts",
        "new.d.ts",
        "old.d.ts",
    ] {
        let plan = super::vitest_plan_for_change(&root, file);
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["test_file"] == "main.test.ts"),
            "{file}: {plan}"
        );
        assert_eq!(plan["warnings"][0]["type"], "unknown-types-version");
    }
}

fn assert_scoped_reader(branch: &str, reader: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/workspaces/versioned-scoped");
    for version in ["modern", "legacy"] {
        let file = format!("packages/reef/{branch}-{version}-leaf.ts");
        let plan = super::vitest_plan_for_change(&root, &file);
        let tests: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(tests, [reader], "{file}: {plan}");
    }
}

#[test]
fn scoped_versioned_value_import() {
    assert_scoped_reader("value", "app/value.test.ts");
}

#[test]
fn scoped_versioned_type_with_fallback() {
    assert_scoped_reader("type", "app/type.test.ts");
}

#[test]
fn scoped_versioned_vitest_import_actual() {
    assert_scoped_reader("actual", "app/actual.test.ts");
}

#[test]
fn scoped_versioned_import_and_require() {
    assert_scoped_reader("import", "app/both.test.ts");
    assert_scoped_reader("require", "app/both.test.ts");
}
