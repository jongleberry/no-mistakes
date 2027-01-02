// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use crate::saved_fixture;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed");
}

fn materialize_git_fixture() -> tempfile::TempDir {
    materialize_git_fixture_named("cargo-deleted-files")
}

fn materialize_git_fixture_named(name: &str) -> tempfile::TempDir {
    let dir = saved_fixture::materialize("test-plan", name);
    git(dir.path(), &["init", "-q"]);
    git(
        dir.path(),
        &["config", "user.email", "test@example.invalid"],
    );
    git(dir.path(), &["config", "user.name", "Test"]);
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "initial"]);
    dir
}

fn plan_json(root: &Path, args: &[&str]) -> Value {
    let mut full = vec![
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    full.extend_from_slice(args);
    full.extend(["--format", "json"]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn plan_json_stdin(root: &Path, diff: &str) -> Value {
    use std::io::Write;
    use std::process::Stdio;
    let bin = env!("CARGO_BIN_EXE_no-mistakes");
    let mut child = Command::new(bin)
        .args([
            "tests",
            "plan",
            "cargo",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--diff-stdin",
            "--format",
            "json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn no-mistakes");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(diff.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn target_projects(plan: &Value) -> Vec<(&str, &str)> {
    plan["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| {
            let args = target["runner_args"].as_array().unwrap();
            let last = args.last().unwrap().as_str().unwrap();
            (target["project"].as_str().unwrap(), last)
        })
        .collect()
}

fn delete_diff(rel: &str, content: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut out = format!(
        "diff --git a/{rel} b/{rel}\ndeleted file mode 100644\n--- a/{rel}\n+++ /dev/null\n@@ -1,{} +0,0 @@\n",
        lines.len()
    );
    for line in lines {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[test]
fn deleted_library_source_selects_renamed_downstream_crate_tests() {
    let dir = materialize_git_fixture();
    let target = dir.path().join("crates/meadow/src/grain.rs");
    let content = std::fs::read_to_string(&target).unwrap();
    std::fs::remove_file(&target).unwrap();

    let manual = plan_json(
        dir.path(),
        &["--changed-file", "crates/meadow/src/grain.rs"],
    );
    assert_eq!(manual["fallback_triggered"], true, "{manual:#}");
    assert!(
        target_projects(&manual).contains(&("bakery", "bake")),
        "{manual:#}"
    );
    assert!(
        !target_projects(&manual)
            .iter()
            .any(|(pkg, _)| *pkg == "breeze" || *pkg == "notes"),
        "{manual:#}"
    );

    let diff = delete_diff("crates/meadow/src/grain.rs", &content);
    let from_diff = plan_json_stdin(dir.path(), &diff);
    assert_eq!(from_diff["fallback_triggered"], true, "{from_diff:#}");
    assert!(
        target_projects(&from_diff).contains(&("bakery", "bake")),
        "{from_diff:#}"
    );
    assert!(
        !target_projects(&from_diff)
            .iter()
            .any(|(pkg, _)| *pkg == "breeze" || *pkg == "notes"),
        "{from_diff:#}"
    );
}

#[test]
fn deleted_test_helper_selects_only_owning_package_tests() {
    let dir = materialize_git_fixture();
    std::fs::remove_file(dir.path().join("crates/bakery/tests/common/mod.rs")).unwrap();

    let plan = plan_json(
        dir.path(),
        &["--changed-file", "crates/bakery/tests/common/mod.rs"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(
        target_projects(&plan).contains(&("bakery", "bake")),
        "{plan:#}"
    );
    assert!(
        !target_projects(&plan)
            .iter()
            .any(|(pkg, _)| *pkg == "breeze" || *pkg == "notes"),
        "{plan:#}"
    );
}

#[test]
fn deleted_included_data_file_selects_including_package_tests() {
    let dir = materialize_git_fixture();
    let target = dir.path().join("crates/notes/src/data.txt");
    let content = std::fs::read_to_string(&target).unwrap();
    std::fs::remove_file(&target).unwrap();

    let manual = plan_json(dir.path(), &["--changed-file", "crates/notes/src/data.txt"]);
    assert_eq!(manual["fallback_triggered"], true, "{manual:#}");
    assert!(
        target_projects(&manual).contains(&("notes", "check")),
        "{manual:#}"
    );
    assert!(
        !target_projects(&manual)
            .iter()
            .any(|(pkg, _)| *pkg == "breeze" || *pkg == "bakery"),
        "{manual:#}"
    );

    let diff = delete_diff("crates/notes/src/data.txt", &content);
    let from_diff = plan_json_stdin(dir.path(), &diff);
    assert_eq!(from_diff["fallback_triggered"], true, "{from_diff:#}");
    assert!(
        target_projects(&from_diff).contains(&("notes", "check")),
        "{from_diff:#}"
    );
}

#[test]
fn deleted_manifest_and_rust_include_in_tests_select_owning_package_tests() {
    let dir = materialize_git_fixture();
    for rel in [
        "crates/notes/tests/sample.txt",
        "crates/notes/tests/common/snippet.rs",
    ] {
        std::fs::remove_file(dir.path().join(rel)).unwrap();
        let plan = plan_json(dir.path(), &["--changed-file", rel]);
        assert_eq!(plan["fallback_triggered"], true, "{rel}: {plan:#}");
        assert!(
            target_projects(&plan).contains(&("notes", "check")),
            "{rel}: {plan:#}"
        );
        assert!(
            !target_projects(&plan)
                .iter()
                .any(|(pkg, _)| *pkg == "breeze" || *pkg == "bakery"),
            "{rel}: {plan:#}"
        );
        git(dir.path(), &["checkout", "--", rel]);
    }
}

#[test]
fn deleted_unreferenced_file_and_unknown_path_do_not_trigger_fallback() {
    let dir = materialize_git_fixture();
    std::fs::remove_file(dir.path().join("crates/notes/src/unused.txt")).unwrap();

    let unused = plan_json(
        dir.path(),
        &["--changed-file", "crates/notes/src/unused.txt"],
    );
    assert_eq!(unused["fallback_triggered"], false, "{unused:#}");
    assert_eq!(unused["selected_tests"], serde_json::json!([]));

    let typo = plan_json(dir.path(), &["--changed-file", "crates/notes/src/typo.rs"]);
    assert_eq!(typo["fallback_triggered"], false, "{typo:#}");
    assert_eq!(typo["selected_tests"], serde_json::json!([]));
    assert!(
        typo["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unknown-changed-file" && w["file"] == "crates/notes/src/typo.rs"),
        "{typo:#}"
    );
}

#[test]
fn deleted_rs_included_by_another_crate_selects_reader_owner_and_dependents() {
    let dir = materialize_git_fixture();
    let rel = "crates/meadow/src/shared.rs";
    std::fs::remove_file(dir.path().join(rel)).unwrap();

    let plan = plan_json(dir.path(), &["--changed-file", rel]);
    let targets = target_projects(&plan);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(targets.contains(&("notes", "check")), "{plan:#}");
    assert!(targets.contains(&("meadow", "--lib")), "{plan:#}");
    assert!(targets.contains(&("bakery", "bake")), "{plan:#}");
    assert!(!targets.iter().any(|(pkg, _)| *pkg == "breeze"), "{plan:#}");
}

#[test]
fn deleted_include_in_unlisted_package_is_bounded_by_configured_dependents() {
    let dir = materialize_git_fixture();
    for rel in ["crates/notes/src/data.txt", "crates/notes/tests/sample.txt"] {
        std::fs::remove_file(dir.path().join(rel)).unwrap();
        let plan = plan_json(
            dir.path(),
            &["--config", "breeze-only.yml", "--changed-file", rel],
        );
        assert_eq!(plan["fallback_triggered"], false, "{rel}: {plan:#}");
        assert_eq!(
            plan["selected_tests"],
            serde_json::json!([]),
            "{rel}: {plan:#}"
        );
        git(dir.path(), &["checkout", "--", rel]);
    }

    std::fs::remove_file(dir.path().join("crates/meadow/src/note.txt")).unwrap();
    let dep_plan = plan_json(
        dir.path(),
        &[
            "--config",
            "bakery-only.yml",
            "--changed-file",
            "crates/meadow/src/note.txt",
        ],
    );
    let targets = target_projects(&dep_plan);
    assert_eq!(dep_plan["fallback_triggered"], true, "{dep_plan:#}");
    assert!(targets.contains(&("bakery", "bake")), "{dep_plan:#}");
    assert!(
        !targets
            .iter()
            .any(|(pkg, _)| *pkg == "breeze" || *pkg == "notes"),
        "{dep_plan:#}"
    );
}

#[test]
fn deleted_shared_fixture_included_by_one_crate_keeps_runtime_reader() {
    let dir = materialize_git_fixture_named("cargo-deleted-files-fallbacks");
    let rel = "fixtures/shared/data.json";
    std::fs::remove_file(dir.path().join(rel)).unwrap();

    let full = plan_json(dir.path(), &["--changed-file", rel]);
    let full_targets = target_projects(&full);
    assert_eq!(full["fallback_triggered"], true, "{full:#}");
    assert!(full_targets.contains(&("alpha", "read_shared")), "{full:#}");
    assert!(full_targets.contains(&("beta", "runtime_read")), "{full:#}");

    let scoped = plan_json(
        dir.path(),
        &["--config", "beta-only.yml", "--changed-file", rel],
    );
    let scoped_targets = target_projects(&scoped);
    assert_eq!(scoped["fallback_triggered"], true, "{scoped:#}");
    assert!(
        scoped_targets.contains(&("beta", "runtime_read")),
        "{scoped:#}"
    );
}

#[test]
fn deleted_library_source_under_fixtures_selects_dependents() {
    let dir = materialize_git_fixture_named("cargo-deleted-files-fallbacks");
    let rel = "crates/meadow/src/fixtures/user.rs";
    std::fs::remove_file(dir.path().join(rel)).unwrap();

    let plan = plan_json(dir.path(), &["--changed-file", rel]);
    let targets = target_projects(&plan);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(targets.contains(&("meadow", "--lib")), "{plan:#}");
    assert!(targets.contains(&("bakery", "bake")), "{plan:#}");
    assert!(
        !targets
            .iter()
            .any(|(pkg, _)| *pkg == "beta" || *pkg == "alpha"),
        "{plan:#}"
    );
}

#[test]
fn deleted_include_in_unlisted_binary_crate_selects_configured_suite() {
    let dir = materialize_git_fixture_named("cargo-deleted-files-fallbacks");
    let rel = "crates/runner/src/banner.txt";
    std::fs::remove_file(dir.path().join(rel)).unwrap();

    let plan = plan_json(
        dir.path(),
        &["--config", "beta-only.yml", "--changed-file", rel],
    );
    let targets = target_projects(&plan);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(targets.contains(&("beta", "runtime_read")), "{plan:#}");
}

#[test]
fn deleted_include_in_shared_multi_owner_source_selects_compiling_packages() {
    let dir = materialize_git_fixture_named("cargo-deleted-files-fallbacks");
    let rel = "crates/alpha/src/shared_data.txt";
    std::fs::remove_file(dir.path().join(rel)).unwrap();

    let plan = plan_json(dir.path(), &["--changed-file", rel]);
    let targets = target_projects(&plan);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(targets.contains(&("alpha", "read_shared")), "{plan:#}");
    assert!(targets.contains(&("meadow", "--lib")), "{plan:#}");
    assert!(targets.contains(&("bakery", "bake")), "{plan:#}");
    assert!(!targets.iter().any(|(pkg, _)| *pkg == "beta"), "{plan:#}");
}

#[test]
fn deleted_or_renamed_build_modules_select_script_consumers() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan");
    let mounted = "cargo-workspace-plan/script-mounted-lib";
    let children = "cargo-mounted-children";
    for (fixture, old, rename, consumed) in [
        (mounted, "kite/src/x.rs", false, true),
        (mounted, "kite/src/x/nested.rs", false, true),
        (mounted, "kite/src/x.rs", true, true),
        (mounted, "kite/src/other.rs", false, false),
        (children, "kite/src/flat.rs", false, true),
        (children, "kite/src/tree/mod.rs", false, true),
    ] {
        let dir = saved_fixture::materialize_path(&cases.join(fixture));
        let file = dir.path().join(old);
        let diff = if rename {
            let new = "kite/src/moved.rs";
            std::fs::rename(file, dir.path().join(new)).unwrap();
            format!("diff --git a/{old} b/{new}\nsimilarity index 100%\nrename from {old}\nrename to {new}\n")
        } else {
            let content = std::fs::read_to_string(&file).unwrap();
            std::fs::remove_file(file).unwrap();
            delete_diff(old, &content)
        };
        let plan = plan_json_stdin(dir.path(), &diff);
        let targets = target_projects(&plan);
        for package in ["glint", "reed"] {
            assert_eq!(
                targets.iter().any(|(name, _)| *name == package),
                consumed,
                "{package} for {old} (rename={rename}): {plan:#}"
            );
        }
        assert!(
            !targets.iter().any(|(name, _)| *name == "spare"),
            "{old}: {plan:#}"
        );
    }
}

#[test]
fn bench_reader_deletion_keeps_resource_and_include_readers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-bench-plan/bench-readers");
    for file in [
        "app/benches/input.rs",
        "app/benches/helper.rs",
        "app/benches/unused.rs",
    ] {
        let dir = saved_fixture::materialize_path(&root);
        let path = dir.path().join(file);
        let diff = delete_diff(file, &std::fs::read_to_string(&path).unwrap());
        std::fs::remove_file(path).unwrap();
        let plan = plan_json_stdin(dir.path(), &diff);
        let warnings = plan["warnings"].as_array().unwrap();
        if file == "app/benches/unused.rs" {
            assert!(
                warnings.iter().any(|w| w["type"] == "cargo-bench-skipped"),
                "{plan}"
            );
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
            continue;
        }
        assert!(
            !warnings.iter().any(|w| w["type"] == "cargo-bench-skipped"),
            "{plan}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w["type"] == "untraced-deleted-file" && w["file"] == file),
            "{plan}"
        );
        assert!(target_projects(&plan).contains(&("app", "read")), "{plan}");
        assert!(
            target_projects(&plan).contains(&("other", "uncertain")),
            "{plan}"
        );
    }
}
