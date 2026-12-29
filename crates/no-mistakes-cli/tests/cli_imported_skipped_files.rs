//! The query commands follow imports into built-in skipped folders, and
//! `check` uses its own file set without admitting them.

use std::path::Path;
use std::process::Command;

fn run(program: &str, root: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    command.output().expect("run command")
}

/// The reports of each command over a Git copy of the fixture.
fn reports(commands: &[&[&str]]) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files/fixture");
    let copy = crate::saved_fixture::materialize_path(&source);
    let root = copy.path().canonicalize().unwrap();
    assert!(run("git", &root, &["init", "-q"]).status.success());
    assert!(run("git", &root, &["add", "-A"]).status.success());

    commands
        .iter()
        .map(|args| {
            let output = run(env!("CARGO_BIN_EXE_no-mistakes"), &root, args);
            format!(
                "$ no-mistakes {}\n{}",
                args.join(" "),
                String::from_utf8_lossy(&output.stdout)
                    .replace(&root.display().to_string(), "<root>")
            )
        })
        .collect()
}

#[test]
fn reverse_queries_count_an_imported_skipped_file_as_a_user() {
    insta::assert_snapshot!(reports(&[
        &["importers", "src/config.ts"],
        &["importers", "src/config.ts", "--tests"],
        &["exports-of", "src/config.ts"],
        &["dead-exports", "src/config.ts"],
        &["call-sites", "src/config.ts", "read"],
    ]));
}

#[test]
fn check_graph_rules_keep_their_findings() {
    insta::assert_snapshot!(reports(&[&["check", "--config", "check.yml"]]));
}

#[test]
fn reverse_queries_return_config_error_instead_of_dropping_skipped_importers() {
    for fixture in [
        "imported-skipped-files-invalid-config",
        "imported-skipped-files-invalid-follow-build-output",
    ] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(fixture)
            .join("fixture");
        let copy = crate::saved_fixture::materialize_path(&source);
        let root = copy.path().canonicalize().unwrap();
        assert!(run("git", &root, &["init", "-q"]).status.success());
        assert!(run("git", &root, &["add", "-A"]).status.success());

        for args in [
            &["importers", "src/config.ts"][..],
            &["exports-of", "src/config.ts"][..],
            &["dead-exports", "src/config.ts"][..],
            &["call-sites", "src/config.ts", "read"][..],
        ] {
            let output = run(env!("CARGO_BIN_EXE_no-mistakes"), &root, args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success(),
                "{fixture} {args:?} should fail on invalid config, stdout={}",
                String::from_utf8_lossy(&output.stdout)
            );
            assert!(
                stderr.contains(".no-mistakes.yml") || stderr.contains("config"),
                "{fixture} {args:?} stderr should mention config error: {stderr}"
            );
        }
    }
}

#[test]
fn dependencies_and_dependents_warn_when_build_output_is_skipped() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files/fixture");
    let copy = crate::saved_fixture::materialize_path(&source);
    let root = copy.path().canonicalize().unwrap();
    assert!(run("git", &root, &["init", "-q"]).status.success());
    assert!(run("git", &root, &["add", "-A"]).status.success());

    let off = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["dependencies", "src/cli.ts", "--format", "json"],
    );
    assert!(off.status.success());
    let off_stderr = String::from_utf8_lossy(&off.stderr);
    assert!(
        off_stderr.contains("filesystem.followBuildOutput: true"),
        "expected stderr warning: {off_stderr}"
    );
    let off_json: serde_json::Value = serde_json::from_slice(&off.stdout).unwrap();
    assert_eq!(off_json["files"], serde_json::json!([]));
    assert_eq!(
        off_json["diagnostics"][0]["kind"],
        "build-output-imports-skipped"
    );

    let flow_off = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["flow", "src/cli.ts", "--format", "json"],
    );
    assert!(flow_off.status.success());
    let flow_off_json: serde_json::Value = serde_json::from_slice(&flow_off.stdout).unwrap();
    assert!(!flow_off_json.to_string().contains("src/build/index.ts"));

    let flow_on = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &[
            "flow",
            "src/cli.ts",
            "--config",
            "follow-build-output.yml",
            "--format",
            "json",
        ],
    );
    assert!(flow_on.status.success());
    let flow_on_json: serde_json::Value = serde_json::from_slice(&flow_on.stdout).unwrap();
    assert!(flow_on_json.to_string().contains("src/build/index.ts"));

    let enabled_src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files-enabled/fixture");
    let enabled_copy = crate::saved_fixture::materialize_path(&enabled_src);
    let enabled_root = enabled_copy.path().canonicalize().unwrap();
    assert!(run("git", &enabled_root, &["init", "-q"]).status.success());
    assert!(run("git", &enabled_root, &["add", "-A"]).status.success());

    let deps_on = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &enabled_root,
        &["dependencies", "src/cli.ts", "--format", "json"],
    );
    assert!(deps_on.status.success());
    let deps_on_json: serde_json::Value = serde_json::from_slice(&deps_on.stdout).unwrap();
    let paths: Vec<&str> = deps_on_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert_eq!(paths, vec!["src/build/index.ts", "src/config.ts"]);
    assert_eq!(deps_on_json["diagnostics"], serde_json::json!([]));

    let rev_on = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &enabled_root,
        &["dependents", "src/config.ts", "--format", "json"],
    );
    assert!(rev_on.status.success());
    assert!(String::from_utf8_lossy(&rev_on.stdout).contains("src/build/index.ts"));

    let imp_on = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &enabled_root,
        &["importers", "src/config.ts", "--format", "json"],
    );
    assert!(imp_on.status.success());
    let imp_json: serde_json::Value = serde_json::from_slice(&imp_on.stdout).unwrap();
    assert_eq!(
        imp_json["directImporters"],
        serde_json::json!(["src/build/index.ts"])
    );
    assert_eq!(imp_json["partial"], false);

    let dead_on = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &enabled_root,
        &["dead-exports", "src/config.ts", "--format", "json"],
    );
    assert!(dead_on.status.success());
    let dead_json: serde_json::Value = serde_json::from_slice(&dead_on.stdout).unwrap();
    assert_eq!(dead_json["anyDead"], false);
    assert_eq!(dead_json["partial"], false);
}

fn fixture_repo(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture");
    let copy = crate::saved_fixture::materialize_path(&source);
    let root = copy.path().canonicalize().unwrap();
    assert!(run("git", &root, &["init", "-q"]).status.success());
    // Respect the fixture's .gitignore independently of machine-wide excludes.
    let add = ["-c", "core.excludesFile=.git/info/exclude", "add", "-A"];
    assert!(run("git", &root, &add).status.success());
    (copy, root)
}

#[test]
fn file_inside_build_folder_counts_omitted_tracked_sibling_import() {
    let (_copy, root) = fixture_repo("imported-skipped-files-build-sibling");

    let off = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["dependencies", "src/build/index.ts", "--format", "json"],
    );
    assert!(off.status.success());
    let stderr = String::from_utf8_lossy(&off.stderr);
    assert!(
        stderr.contains("filesystem.followBuildOutput: true"),
        "{stderr}"
    );
    let off_json: serde_json::Value = serde_json::from_slice(&off.stdout).unwrap();
    assert_eq!(off_json["files"], serde_json::json!([]));
    assert_eq!(
        off_json["diagnostics"][0]["kind"],
        "build-output-imports-skipped"
    );
    let detail = off_json["diagnostics"][0]["detail"].as_str().unwrap();
    assert!(detail.starts_with("1 import "), "{detail}");

    let clean = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["dependencies", "src/build/clean.ts", "--format", "json"],
    );
    assert!(clean.status.success());
    let clean_json: serde_json::Value = serde_json::from_slice(&clean.stdout).unwrap();
    let clean_paths: Vec<&str> = clean_json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert_eq!(clean_paths, vec!["src/shared.ts"]);
    assert_eq!(clean_json["diagnostics"], serde_json::json!([]));
}

#[test]
fn missing_and_gitignored_build_output_targets_are_not_counted() {
    let (_copy, root) = fixture_repo("imported-skipped-files-untracked-targets");

    assert!(root.join(".gitignore").is_file());
    for entry in ["src/missing-targets.ts", "src/ignored-targets.ts"] {
        let output = run(
            env!("CARGO_BIN_EXE_no-mistakes"),
            &root,
            &["dependencies", entry, "--format", "json"],
        );
        assert!(output.status.success());
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let paths: Vec<&str> = json["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["path"].as_str())
            .collect();
        assert!(paths.is_empty(), "{entry}: {paths:?}");
        assert_eq!(json["diagnostics"], serde_json::json!([]), "{entry}");
    }

    let tracked = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["dependencies", "src/tracked-targets.ts", "--format", "json"],
    );
    assert!(tracked.status.success());
    let json: serde_json::Value = serde_json::from_slice(&tracked.stdout).unwrap();
    let paths: Vec<&str> = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert!(paths.is_empty(), "{paths:?}");
    assert_eq!(
        json["diagnostics"][0]["kind"],
        "build-output-imports-skipped"
    );
    let detail = json["diagnostics"][0]["detail"].as_str().unwrap();
    assert!(detail.starts_with("4 imports "), "{detail}");
}

fn dep_paths(json: &serde_json::Value) -> Vec<&str> {
    json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect()
}

#[test]
fn value_import_does_not_hide_skipped_type_import_of_same_specifier() {
    let (_copy, root) = fixture_repo("imported-skipped-files-value-before-type");

    for entry in ["src/value-then-type.ts", "src/duplicate-type.ts"] {
        let output = run(
            env!("CARGO_BIN_EXE_no-mistakes"),
            &root,
            &["dependencies", entry, "--format", "json"],
        );
        assert!(output.status.success(), "{entry}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            dep_paths(&json),
            vec!["packages/pkg/src/api.ts"],
            "{entry}: {json}"
        );
        assert_eq!(
            json["diagnostics"][0]["kind"], "build-output-imports-skipped",
            "{entry}: {json}"
        );
        let detail = json["diagnostics"][0]["detail"].as_str().unwrap();
        assert!(detail.starts_with("1 import "), "{entry}: {detail}");
    }

    let clean = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &["dependencies", "src/value-only.ts", "--format", "json"],
    );
    assert!(clean.status.success());
    let clean_json: serde_json::Value = serde_json::from_slice(&clean.stdout).unwrap();
    assert_eq!(dep_paths(&clean_json), vec!["packages/pkg/src/api.ts"]);
    assert_eq!(clean_json["diagnostics"], serde_json::json!([]));
}

#[test]
fn fixtures_path_before_dist_is_not_counted_as_skipped_build_output() {
    let (_first_copy, first_root) = fixture_repo("imported-skipped-files-fixtures-before-dist");
    let first_deps = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &first_root,
        &["dependencies", "src/entry.ts", "--format", "json"],
    );
    assert!(first_deps.status.success());
    let first_deps_json: serde_json::Value = serde_json::from_slice(&first_deps.stdout).unwrap();
    assert_eq!(
        dep_paths(&first_deps_json),
        vec!["fixtures/item.ts", "src/shared.ts"]
    );
    assert_eq!(first_deps_json["diagnostics"], serde_json::json!([]));

    let first_imp = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &first_root,
        &["importers", "src/shared.ts", "--format", "json"],
    );
    assert!(first_imp.status.success());
    let first_imp_json: serde_json::Value = serde_json::from_slice(&first_imp.stdout).unwrap();
    assert_eq!(
        first_imp_json["directImporters"],
        serde_json::json!(["fixtures/item.ts"])
    );
    assert_eq!(first_imp_json["partial"], false);
    assert_eq!(first_imp_json["incompleteFiles"], serde_json::json!([]));

    let (_second_copy, second_root) = fixture_repo("imported-skipped-files-dist-before-fixtures");
    let second_deps = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &second_root,
        &["dependencies", "src/entry.ts", "--format", "json"],
    );
    assert!(second_deps.status.success());
    let second_deps_json: serde_json::Value = serde_json::from_slice(&second_deps.stdout).unwrap();
    assert_eq!(
        dep_paths(&second_deps_json),
        vec!["fixtures/item.ts", "src/shared.ts"]
    );
    assert_eq!(
        second_deps_json["diagnostics"][0]["kind"],
        "build-output-imports-skipped"
    );
    let detail = second_deps_json["diagnostics"][0]["detail"]
        .as_str()
        .unwrap();
    assert!(detail.starts_with("1 import "), "{detail}");

    let second_imp = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &second_root,
        &["importers", "src/shared.ts", "--format", "json"],
    );
    assert!(second_imp.status.success());
    let second_imp_json: serde_json::Value = serde_json::from_slice(&second_imp.stdout).unwrap();
    assert_eq!(second_imp_json["partial"], true);
    assert!(
        !second_imp_json["incompleteFiles"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{second_imp_json}"
    );
}

fn source_policy(args: &[&str]) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/source-policy/fixture");
    let mut command = args.to_vec();
    command.extend(["--root", ".", "--format", "json"]);
    let output = run(env!("CARGO_BIN_EXE_no-mistakes"), &root, &command);
    serde_json::from_slice(&output.stdout).expect("JSON report")
}

#[test]
fn source_policy_keeps_only_the_short_handwritten_caller() {
    let report = source_policy(&["call-sites", "helper.ts", "helper"]);
    assert_eq!(report["partial"], true);
    assert_eq!(report["callSites"].as_array().unwrap().len(), 1);
    assert_eq!(report["callSites"][0]["file"], "control.ts");
    let gaps = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 3);
    for (gap, (file, setting)) in gaps.iter().zip([
        ("app.min.js", "skipMinified"),
        ("large.ts", "maxFileSize"),
        ("vendor/listed.ts", "skipFiles"),
    ]) {
        assert_eq!(gap["file"], file);
        assert!(gap["message"].as_str().unwrap().contains(setting));
    }
}

#[test]
fn source_policy_preserves_changed_import_targets_and_incomplete_checks() {
    let report = source_policy(&["dependencies", "vendor.test.ts"]);
    assert_eq!(report["files"][0]["path"], "vendor/listed.ts");
    let plan = source_policy(&[
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--changed-file",
        "vendor/listed.ts",
    ]);
    assert_eq!(plan["selected_tests"][0]["test_file"], "vendor.test.ts");
    let check = source_policy(&["check"]);
    assert_eq!(
        check["incomplete"][0]["consumer"],
        "unconstructed-error-class"
    );
    assert_eq!(check["warnings"].as_array().unwrap().len(), 2);
}

#[test]
fn source_policy_complexity_reports_automatic_skips_only() {
    let report = source_policy(&["check", "--config", "complexity.yml"]);
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    for (finding, (path, setting)) in findings.iter().zip([
        ("app.min.js", "filesystem.skipMinified"),
        ("large.ts", "filesystem.maxFileSize"),
    ]) {
        assert_eq!(finding["file"], path);
        assert_eq!(finding["target"], "unanalyzable");
        assert!(finding["message"].as_str().unwrap().contains(setting));
    }
}

#[test]
fn source_policy_listed_files_are_quiet() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/codebase-analysis");
    let imports = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &base.join("source-policy/fixture"),
        &["import-usages", "vendor/listed.ts", "--format", "json"],
    );
    assert!(imports.status.success());
    assert!(!String::from_utf8_lossy(&imports.stderr).contains("listed.ts"));
    let report: serde_json::Value = serde_json::from_slice(&imports.stdout).unwrap();
    assert_eq!(report["warnings"][0]["path"], "vendor/listed.ts");
    let infra = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &base.join("terraform-basic/fixture"),
        &[
            "infra",
            "--config",
            "skip.yml",
            "outputs",
            "infra/modules/network",
        ],
    );
    assert!(infra.status.success(), "{infra:?}");
    assert!(!String::from_utf8_lossy(&infra.stderr).contains("main.tf"));
}

#[path = "cli_imported_skipped_files/build_tests.rs"]
mod build_tests;

#[path = "cli_imported_skipped_files/sql_tests.rs"]
mod sql_tests;
