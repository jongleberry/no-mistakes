use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn cli_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.env(
        "CARGO_BIN_EXE_no-mistakes",
        env!("CARGO_BIN_EXE_no-mistakes"),
    );
    command
}

#[test]
fn workspace_types_versions_patterns_and_redirects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes/fixtures/workspaces/types-versions-patterns");
    let output = cli_command()
        .args(["resolve-check", "forms.ts", "--root"])
        .arg(&root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let expected = [
        ("cove/foo", "modules/cove/modern/foo.d.ts"),
        ("cove/bar", "modules/cove/modern/bar/index.d.ts"),
        ("cove", "modules/cove/modern/index.d.ts"),
        ("spray", "modules/spray/first.d.ts"),
        ("bay/foo.bar", "modules/shared/foo.bar.d.ts"),
        ("bay", "modules/shared/index.d.ts"),
        ("dune", "modules/dune/index.d.ts"),
        ("atoll", "modules/atoll/index.ts"),
        ("atoll/sub", "modules/atoll/types/sub.d.ts"),
        ("shoal", "modules/shoal/index.ts"),
        ("shoal/sub", "modules/shoal/modern/index.js"),
        ("shoal/card", "modules/shoal/modern/card.tsx"),
        ("strand", "modules/strand/modern/index.d.ts"),
        ("strand/view", "modules/strand/modern/view.d.ts"),
        ("strand/sea", "modules/strand/modern/sea.d.mts"),
        ("strand/style", "modules/strand/modern/shell.d.css.ts"),
        ("strand/bay", "modules/strand/bay/index.ts"),
        ("delta/point", "modules/delta/point.ts"),
        ("delta/data", "modules/delta/modern/data.json"),
        ("delta/lake", "modules/delta/lake/modern/index.d.ts"),
        ("inlet", "modules/inlet/modern/index.d.ts"),
        ("tarn/sub", "modules/tarn/public.d.ts"),
        (
            "delta/estuary",
            "modules/delta/modern/estuary/modern/index.d.ts",
        ),
        ("delta/mouth", "unresolved"),
        ("delta/brook.ts", "modules/delta/modern/brook.js"),
        ("delta/sand.mts", "modules/delta/modern/sand.mjs"),
        ("delta/port.cts", "modules/delta/modern/port.cjs"),
        ("delta/dune.js", "modules/delta/modern/dune.jsx"),
        ("delta/pool.tsx", "modules/delta/modern/pool.js"),
        ("delta/gate.d.ts", "modules/delta/modern/gate.js"),
        ("delta/mist.ts", "modules/delta/modern/mist.d.ts"),
        ("rill", "modules/rill/dist/index.js"),
        ("weir", "modules/weir/index.d.ts"),
        ("ford", "modules/ford/modern/index.js"),
        ("loch", "unresolved"),
        ("mire", "modules/mire/modern/index.js"),
        ("fen", "modules/fen/dist/index.js"),
        ("tufa", "modules/tufa/index.ts"),
        ("marl", "modules/marl/dist/foo.js"),
        ("slate", "unresolved"),
        ("chalk", "modules/chalk/dist/foo/index.js"),
        ("delta/crag", "modules/delta/crag/index.ts"),
        ("bank", "modules/shared/runtime.js"),
        ("delta/spur.js", "modules/delta/modern/spur.js.d.ts"),
        ("delta/ridge.js", "modules/delta/modern/ridge.d.ts"),
        ("silt", "modules/silt/dist/foo.js.js"),
        ("clay", "modules/clay/dist/foo.js/index.js"),
        ("pebble/sub", "modules/pebble/legacy/sub.d.ts"),
        ("pebble/other", "modules/pebble/legacy/other.ts"),
        ("delta/sandbar", "modules/delta/sandbar.js"),
        ("delta/coral", "modules/delta/coral/index.d.ts"),
        ("brine", "modules/brine/data.json"),
        ("salt", "modules/salt/index.d.ts"),
        ("quay/jetty", "modules/quay/legacy/jetty.d.ts"),
        ("quay/dock", "modules/quay/modern/dock/index.d.ts"),
        ("inletbank", "modules/outer/inletbank/modern/index.d.ts"),
        ("outer/inletbank", "modules/outer/inletbank.ts"),
        ("delta/point/", "modules/delta/point/index.d.ts"),
        (
            "outer/inletbank/",
            "modules/outer/inletbank/modern/index.d.ts",
        ),
    ];
    let imports = report["imports"].as_array().unwrap();
    assert_eq!(imports.len(), expected.len());
    for (row, (specifier, target)) in imports.iter().zip(expected) {
        assert_eq!(row["specifier"], specifier);
        let field = if target == "unresolved" {
            "status"
        } else {
            "resolved"
        };
        assert_eq!(row[field], target, "{specifier}: {row}");
    }
    for file in [
        "modules/lagoon/index.d.ts",
        "modules/lagoon/modern/index.d.ts",
    ] {
        let plan = vitest_plan_for_change(&root, file);
        assert_eq!(plan["selected_tests"][0]["test_file"], "reader.test.ts");
        assert!(plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["file"] == "reader.test.ts"
                && warning["message"].as_str().unwrap().contains("#lagoon")
        }));
    }
}

#[test]
fn workspace_types_versions_retains_possible_readers_without_guessing_a_compiler() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../no-mistakes/fixtures/workspaces");
    let root = fixtures.join("types-versions-unknown");
    let modern = "modules/reef/modern/index.d.ts";
    let legacy = "modules/reef/index.d.ts";
    let reader = "reader.test.ts";
    let mut resolve = cli_command();
    let report = resolve
        .args(["resolve-check", reader, "--root"])
        .arg(&root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(report.status.success());
    let resolution: Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(resolution["imports"][0]["status"], "unknown");
    let mut alias = cli_command();
    let result = run_json(
        alias
            .args(["resolve-check", "alias/local.test.ts", "--root"])
            .arg(&root)
            .args(["--format", "json"]),
    );
    assert_eq!(result["imports"][0]["resolved"], "alias/local.ts");
    assert_eq!(resolution["unresolved"], serde_json::json!([]));
    for (file, direct) in [(legacy, vec!["runtime.ts"]), (modern, vec![])] {
        let mut graph = cli_command();
        let query = run_json(
            graph
                .args(["dependents", file, "--root"])
                .arg(&root)
                .args(["--format", "json"]),
        );
        let expected = if file == legacy {
            serde_json::json!([{"path":"runtime.ts","depth":1,"via":["workspace"]}])
        } else {
            serde_json::json!([])
        };
        assert_eq!(query["files"], expected, "{file}: {query}");
        assert_eq!(query["diagnostics"][0]["kind"], "unknown-types-version");
        assert_eq!(query["diagnostics"][0]["file"], reader);
        assert_eq!(query["diagnostics"].as_array().unwrap().len(), 1);
        let mut reverse = cli_command();
        let report = run_json(
            reverse
                .args(["dead-exports", file, "--root"])
                .arg(&root)
                .args(["--format", "json"]),
        );
        assert_eq!(report["partial"], true);
        assert_eq!(report["anyDead"], false);
        assert_eq!(report["results"][0]["uncertain"], true);
        let reverse_impact = run_json(
            cli_command()
                .args(["importers", file, "--tests", "--root"])
                .arg(&root)
                .args(["--format", "json"]),
        );
        assert_eq!(reverse_impact["directImporters"], serde_json::json!(direct));
        assert_eq!(
            reverse_impact["testImpact"]["tests"],
            serde_json::json!([reader])
        );
        assert_eq!(reverse_impact["partial"], true);
        let symbol_plan = run_json(
            cli_command()
                .args([
                    "tests",
                    "impact",
                    "--symbols",
                    &format!("{file}#Tag"),
                    "--root",
                ])
                .arg(&root)
                .arg("--json"),
        );
        assert_eq!(symbol_plan["selected_tests"][0]["test_file"], reader);
        assert_eq!(symbol_plan["warnings"][0]["type"], "unknown-types-version");
        assert_eq!(report["incompleteFiles"].as_array().unwrap().len(), 1);
        assert_eq!(report["incompleteFiles"][0]["file"], reader);
        assert_eq!(
            report["incompleteFiles"][0]["reason"],
            "unknown-types-version"
        );
        let plan = vitest_plan_for_change(&root, file);
        assert_eq!(plan["selected_tests"][0]["test_file"], reader);
        assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
        assert_eq!(plan["warnings"][0]["type"], "unknown-types-version");
    }
    for (name, expected) in [
        ("types-versions-universal", modern),
        ("types-versions-legacy", legacy),
    ] {
        let root = fixtures.join(name);
        let mut command = cli_command();
        let report = run_json(
            command
                .args(["resolve-check", reader, "--root"])
                .arg(&root)
                .args(["--format", "json"]),
        );
        assert_eq!(report["imports"][0]["resolved"], expected, "{name}");
        assert_eq!(
            vitest_plan_for_change(&root, expected)["selected_tests"][0]["test_file"],
            reader
        );
    }
}

fn run_json(command: &mut Command) -> Value {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/workspace-resolution"),
    )
}

fn framework_project_alias_fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/framework-project-alias"),
    )
}

fn unresolved_package_extends_fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/unresolved-package-extends"),
    )
}

pub(super) fn nested_discovery_fixture_root(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery")
            .join(name),
    )
}

pub(super) fn dependencies(root: &Path, file: &str, tsconfig: Option<&str>) -> Value {
    let mut command = cli_command();
    command
        .args(["dependencies", file, "--root"])
        .arg(root)
        .args(["--relationship", "import", "--format", "json"]);
    if let Some(tsconfig) = tsconfig {
        command.args(["--tsconfig", tsconfig]);
    }
    run_json(&mut command)
}

pub(super) fn dependents(root: &Path, file: &str) -> Value {
    let mut command = cli_command();
    command
        .args(["dependents", file, "--root"])
        .arg(root)
        .args(["--relationship", "import", "--format", "json"]);
    run_json(&mut command)
}

pub(super) fn paths(report: &Value) -> Vec<&str> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["path"].as_str())
        .collect()
}

pub(super) fn modules(report: &Value) -> Vec<&str> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["module"].as_str())
        .collect()
}

pub(super) fn vitest_plan_for_change(root: &Path, changed_file: &str) -> Value {
    let mut command = cli_command();
    command
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args(["--changed-file", changed_file, "--format", "json"]);
    run_json(&mut command)
}

pub(super) fn check(root: &Path) -> Value {
    let mut command = cli_command();
    command
        .args(["check", "--root"])
        .arg(root)
        .args(["--format", "json"]);
    run_json(&mut command)
}

pub(super) fn flow_dependencies(root: &Path, file: &str, tsconfig: Option<&str>) -> Value {
    let mut command = cli_command();
    command.args(["flow", file, "--root"]).arg(root);
    if let Some(config) = tsconfig {
        command.args(["--tsconfig", config]);
    }
    command.args([
        "--direction",
        "deps",
        "--depth",
        "1",
        "--relationship",
        "import",
        "--format",
        "json",
    ]);
    run_json(&mut command)
}

fn test_plan(root: &Path) -> Value {
    let mut command = cli_command();
    command
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args([
            "--changed-file",
            "packages/shared/src/message.ts",
            "--format",
            "json",
        ]);
    run_json(&mut command)
}

#[test]
fn automatic_workspace_configs_keep_conflicting_aliases_isolated() {
    let root = fixture_root();
    let web = dependencies(&root, "apps/web/src/entry.ts", None);
    let worker = dependencies(&root, "services/worker/src/entry.ts", None);

    assert!(
        paths(&web).contains(&"apps/web/src/runtime/value.ts"),
        "{web:#?}"
    );
    assert!(!paths(&web).contains(&"services/worker/src/runtime/value.ts"));
    assert!(
        paths(&worker).contains(&"services/worker/src/runtime/value.ts"),
        "{worker:#?}"
    );
    assert!(!paths(&worker).contains(&"apps/web/src/runtime/value.ts"));
    assert!(
        paths(&web).contains(&"packages/shared/src/message.ts"),
        "{web:#?}"
    );
    assert!(
        paths(&worker).contains(&"packages/shared/src/message.ts"),
        "{worker:#?}"
    );
}

#[test]
fn explicit_workspace_tsconfig_forces_legacy_single_config_mode() {
    let root = fixture_root();
    let forced = dependencies(
        &root,
        "services/worker/src/entry.ts",
        Some("apps/web/tsconfig.json"),
    );
    let paths = paths(&forced);

    assert!(
        paths.contains(&"apps/web/src/runtime/value.ts"),
        "{forced:#?}"
    );
    assert!(
        !paths.contains(&"services/worker/src/runtime/value.ts"),
        "{forced:#?}"
    );
}

#[test]
fn workspace_shared_source_change_selects_importing_project_tests() {
    let plan = test_plan(&fixture_root());
    let selected = plan["selected_tests"].as_array().unwrap();
    let files = selected
        .iter()
        .filter_map(|test| test["test_file"].as_str())
        .collect::<Vec<_>>();

    assert!(files.contains(&"apps/web/tests/entry.test.ts"), "{plan:#?}");
    assert!(
        files.contains(&"services/worker/tests/entry.test.ts"),
        "{plan:#?}"
    );
}

#[test]
fn framework_config_alias_discovers_project_tests_with_the_importers_tsconfig() {
    let root = framework_project_alias_fixture_root();
    let mut command = cli_command();
    command
        .args(["tests", "plan", "vitest", "--root"])
        .arg(&root)
        .args([
            "--changed-file",
            "apps/web/src/value.ts",
            "--format",
            "json",
        ]);
    let plan = run_json(&mut command);
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| { test["test_file"] == "apps/web/tests/value.impact.ts" }),
        "{plan:#?}"
    );
}

#[test]
fn symlinked_workspace_root_keeps_alias_targets_in_graph_namespace() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/symlink-workspace/link"),
    );
    let report = dependencies(&root, "src/entry.ts", None);
    assert!(paths(&report).contains(&"src/value.ts"), "{report:#?}");
    assert_eq!(report["tsconfig_provenance"][0]["config"], "tsconfig.json");
}

#[test]
fn automatic_workspace_diagnostics_are_stable_and_identify_ambiguous_ownership() {
    let root = fixture_root();
    let first = dependencies(&root, "apps/ambiguous/src/entry.ts", None);
    let second = dependencies(&root, "apps/ambiguous/src/entry.ts", None);

    assert_eq!(first["diagnostics"], second["diagnostics"]);
    let diagnostics = first["diagnostics"].as_array().unwrap();
    let ambiguous = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.to_string().contains("ambiguous"))
        .unwrap_or_else(|| panic!("expected an ambiguous ownership diagnostic: {diagnostics:#?}"));
    let rendered = ambiguous.to_string();
    assert!(rendered.contains("tsconfig.a.json"), "{ambiguous:#?}");
    assert!(rendered.contains("tsconfig.b.json"), "{ambiguous:#?}");
}

#[test]
fn invalid_automatic_root_config_warns_instead_of_aborting() {
    let root = fixture_root().join("invalid-extends");
    let report = dependencies(&root, "src/entry.ts", None);
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| diagnostic["kind"] == "invalid-extends"));
}

#[test]
fn unresolved_package_extends_warns_but_keeps_local_aliases() {
    let root = unresolved_package_extends_fixture_root();
    let report = dependencies(&root, "src/entry.ts", None);

    assert!(paths(&report).contains(&"src/value.ts"), "{report:#?}");
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| {
            diagnostic["kind"] == "invalid-extends"
                && diagnostic["detail"]
                    .as_str()
                    .is_some_and(|detail| detail.contains("@missing/tsconfig"))
        }));
}

#[path = "cli_workspace_tsconfig_versioned_readers.rs"]
mod versioned_readers;
