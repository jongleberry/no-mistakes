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
