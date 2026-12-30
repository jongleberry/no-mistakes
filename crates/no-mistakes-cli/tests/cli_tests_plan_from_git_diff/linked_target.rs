use super::{bin, copy_dir_all, fixture_dir, git_commit_all, setup_git_repo};
use serde_json::{json, Value};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

fn report(root: &Path, args: &[&str], change: &[&str]) -> Value {
    let output = Command::new(bin())
        .current_dir(root)
        .args(args)
        .args(change)
        .args(["--root", ".", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn linked_target_selects_only_in_root_importers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), &root);
    std::fs::copy(fixture.join("external.ts"), dir.path().join("external.ts")).unwrap();
    for (target, name) in [
        ("src/price.ts", "file.ts"),
        ("file.ts", "chain.ts"),
        ("src", "folder"),
        ("../external.ts", "external.ts"),
        ("loop.ts", "loop.ts"),
    ] {
        symlink(target, root.join(name)).unwrap();
    }
    setup_git_repo(&root);
    std::fs::copy(fixture.join("after.ts"), root.join("src/price.ts")).unwrap();
    git_commit_all(&root, "edit the shared target");

    for (change, input) in [
        (["--changed-file", "src/price.ts"], "src/price.ts"),
        (["--base", "HEAD~1"], "src/price.ts"),
        (["--changed-file", "chain.ts"], "chain.ts"),
    ] {
        let plan = report(&root, &["tests", "plan", "vitest"], &change);
        assert_eq!(plan["changed_files"], json!([input]));
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(
            selected,
            ["chain.test.ts", "file.test.ts", "folder.test.ts"],
            "{plan}"
        );
        assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");
        let impact = report(&root, &["impacted-checks"], &change);
        assert_eq!(impact["changed_files"], json!([input]));
        assert_eq!(impact["fallback_triggered"], false, "{impact}");
        assert_eq!(impact["checks"][0]["files"], json!(selected), "{impact}");
    }
    let generic = report(
        &root,
        &["impacted-checks", "--generic-only"],
        &["--changed-file", "file.ts"],
    );
    assert_eq!(generic["changed_files"], json!(["file.ts"]));
    let reverse = report(&root, &["dependents"], &["src/price.ts"]);
    assert_eq!(reverse["files"], json!([]));
    let forward = report(&root, &["dependencies"], &["file.test.ts"]);
    let files = forward["files"].as_array().unwrap();
    assert!(
        files.iter().any(|file| file["path"] == "file.ts"),
        "{forward}"
    );
    assert!(
        files.iter().all(|file| file["path"] != "src/price.ts"),
        "{forward}"
    );
}

#[test]
fn linked_regression_manual_deletion_with_one_alias() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), root);
    std::fs::copy(
        fixture.join("removed.test.ts"),
        root.join("removed.test.ts"),
    )
    .unwrap();
    symlink("src/price.ts", root.join("file.ts")).unwrap();
    let removed = root.join("src/removed.ts");
    std::fs::copy(root.join("src/price.ts"), &removed).unwrap();
    setup_git_repo(root);
    std::fs::remove_file(removed).unwrap();
    let plan = report(
        root,
        &["tests", "plan", "vitest"],
        &[
            "--changed-file",
            "src/removed.ts",
            "--changed-file",
            "src/price.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "file.test.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][1]["test_file"], "removed.test.ts",
        "{plan}"
    );
}

#[test]
fn linked_regression_file_inside_linked_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), root);
    std::fs::copy(fixture.join("mixed.test.ts"), root.join("mixed.test.ts")).unwrap();
    symlink("../unrelated.ts", root.join("src/alias.ts")).unwrap();
    symlink("src", root.join("folder")).unwrap();
    symlink("..", root.join("src/back")).unwrap();
    let plan = report(
        root,
        &["tests", "plan", "vitest"],
        &["--changed-file", "unrelated.ts"],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "mixed.test.ts",
        "{plan}"
    );
    assert_eq!(plan["changed_files"], json!(["unrelated.ts"]));
}

#[test]
fn linked_chains_many_globstar_triggers_succeed() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/many-triggers"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "src/t20/data.json"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    let files: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| &test["test_file"])
        .collect();
    assert_eq!(files, ["app.test.ts"], "{plan}");
}

#[test]
fn wildcard_read_crosses_directory_link_into_file_link() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/wildcard-file-link"), dir.path());
    symlink("../vendor/foo", dir.path().join("packages/foo")).unwrap();
    symlink(
        "../../shared/config.json",
        dir.path().join("vendor/foo/config.json"),
    )
    .unwrap();
    setup_git_repo(dir.path());
    let edited = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/config.json"],
    );
    assert_eq!(edited["fallback_triggered"], false, "{edited}");
    let selected: Vec<_> = edited["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, ["wildcard.test.ts"], "{edited}");

    std::fs::remove_file(dir.path().join("vendor/foo/config.json")).unwrap();
    symlink(
        "../../other.json",
        dir.path().join("vendor/foo/config.json"),
    )
    .unwrap();
    git_commit_all(dir.path(), "retarget inner config");
    let retargeted = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--base", "HEAD~1"],
    );
    assert_eq!(retargeted["fallback_triggered"], false, "{retargeted}");
    let selected: Vec<_> = retargeted["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(selected, ["wildcard.test.ts"], "{retargeted}");
}

#[test]
fn workflow_package_script_resolves_from_manifest_link_directory() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/workflow-package"), dir.path());
    symlink("pkgs/app", dir.path().join("app")).unwrap();
    symlink(
        "../../shared/package.json",
        dir.path().join("pkgs/app/package.json"),
    )
    .unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "pkgs/app/run.js"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "workflow.test.ts",
        "{plan}"
    );
    let unrelated = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/run.js"],
    );
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
    assert_eq!(unrelated["selected_tests"], json!([]), "{unrelated}");
}

#[test]
fn linked_src_proxy_triggers_global_config_fallback() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/linked-proxy"), dir.path());
    symlink("shared_src", dir.path().join("src")).unwrap();
    let plan = report(
        dir.path(),
        &[
            "tests",
            "plan",
            "vitest",
            "--environment",
            "ci",
            "--full-suite-threshold",
            "off",
        ],
        &["--changed-file", "shared_src/proxy.ts"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], "app.test.ts", "{plan}");
}

#[test]
fn linked_python_cross_package_import_and_patch() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/python-cross-pkg"), dir.path());
    symlink(
        "../../../shared",
        dir.path().join("pkg_b/src/shared_lib/alias"),
    )
    .unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "python", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.py"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], "pkg_a/test_a.py", "{plan}");
}

#[test]
fn go_import_through_link_excludes_test_files() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/go-test-file"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "go", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price_test.go"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let files: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["src/price_test.go"], "{plan}");
}

#[test]
fn linked_go_testdata_selects_package_tests() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/go-testdata"), dir.path());
    symlink("../shared/fixtures", dir.path().join("pkg/testdata")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "go", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/fixtures/x.json"],
    );
    assert_eq!(plan["changed_files"], json!(["shared/fixtures/x.json"]), "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], "pkg/a_test.go", "{plan}");
    let via_testdata = plan["selected_tests"][0]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["via"] == json!(["go-testdata"]));
    assert!(via_testdata, "{plan}");
}

#[test]
fn untraced_change_behind_directory_link_falls_back_to_linking_package() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/untraced-fallback"), dir.path());
    symlink("../../shared", dir.path().join("services/api/shared")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "python", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/plugin.py"],
    );
    assert_eq!(plan["changed_files"], json!(["shared/plugin.py"]), "{plan}");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "services/api/test_api.py",
        "{plan}"
    );
}

#[test]
fn linked_directory_named_python_modules() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/named"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "python", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price.py"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
    let files: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert!(files.contains(&"test_dynamic.py"), "{plan}");
    assert!(files.contains(&"test_patch.py"), "{plan}");
}

#[test]
fn linked_directory_path_parity() {
    let fixture = fixture_dir("linked-target/paths");
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture.join("common"), dir.path());
    copy_dir_all(&fixture.join("alias"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "src/spawn.js"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], "spawn.test.ts", "{plan}");
}

#[test]
fn linked_cargo_fixtures_selects_package_tests() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/cargo-fixtures"), dir.path());
    symlink("../../shared_data", dir.path().join("crates/app/fixtures")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--changed-file", "shared_data/sample.json"],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "crates/app/tests/app_test.rs",
        "{plan}"
    );
}

#[test]
fn linked_ruby_cross_app_require_by_name() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-cross-app"), dir.path());
    symlink("../../shared", dir.path().join("apps/b/alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.rb"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "apps/a/test/a_test.rb",
        "{plan}"
    );
}

#[test]
fn linked_ruby_require_with_dotted_name_probes_exact_file() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-dotted"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let dotted = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price.service.rb"],
    );
    assert_eq!(dotted["fallback_triggered"], false, "{dotted}");
    assert_eq!(
        dotted["selected_tests"][0]["test_file"], "test/total_test.rb",
        "{dotted}"
    );
}

#[test]
fn dart_relative_import_leaving_package_follows_directory_link() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/dart-cross-pkg"), dir.path());
    symlink("shared", dir.path().join("shared_link")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "dart", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.dart"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "pkg_a/test/a_test.dart",
        "{plan}"
    );
}

#[test]
fn rust_path_module_behind_link_outside_packages_gets_edge() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/rust-outside-pkg"), dir.path());
    symlink("shared", dir.path().join("linked")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.rs"],
    );
    let via_rust = plan["selected_tests"][0]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["via"] == json!(["rust"]));
    assert!(via_rust, "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "crates/app/tests/app_test.rs",
        "{plan}"
    );
}

#[path = "linked_nested_files.rs"]
mod linked_nested_files;

#[test]
fn trigger_on_linked_directory_fires_for_inner_file_link() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/many-triggers"), dir.path());
    let src_data = dir.path().join("src/t20/data.json");
    let target = dir.path().join("target.json");
    let other = dir.path().join("other.json");
    std::fs::rename(&src_data, &target).unwrap();
    std::fs::copy(&target, &other).unwrap();
    symlink("../../target.json", &src_data).unwrap();
    symlink("src", dir.path().join("alias")).unwrap();
    setup_git_repo(dir.path());

    // Editing the final target fires the trigger on alias/**.
    let edited = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "target.json"],
    );
    assert_eq!(edited["fallback_triggered"], true, "{edited}");
    assert_eq!(edited["selected_tests"][0]["test_file"], "app.test.ts", "{edited}");

    // Retargeting the inner file link fires the trigger on alias/**.
    std::fs::remove_file(&src_data).unwrap();
    symlink("../../other.json", &src_data).unwrap();
    git_commit_all(dir.path(), "retarget inner trigger file");
    let retargeted = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--base", "HEAD~1"],
    );
    assert_eq!(retargeted["fallback_triggered"], true, "{retargeted}");
    assert_eq!(retargeted["selected_tests"][0]["test_file"], "app.test.ts", "{retargeted}");
}

#[path = "linked_paths_layer1.rs"]
mod linked_paths_layer1;
