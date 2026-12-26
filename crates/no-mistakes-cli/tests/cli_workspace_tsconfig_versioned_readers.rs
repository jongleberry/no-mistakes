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
