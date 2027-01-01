use super::{git_commit, git_init, saved_fixture, Path};
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const TEST: &str = "birch/e2e/wing.spec.ts";

fn assert_consumer(root: &Path, args: &[&str], changed: &str) {
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(output.status.success(), "{args:?} {output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "package-dependency-untraceable"
                || w["type"] == "lockfile-no-baseline"),
        "{args:?} {plan}"
    );
    if args[0] == "impacted-checks" {
        let checks = plan["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 1, "{args:?} {plan}");
        assert_eq!(checks[0]["files"], json!([TEST]), "{args:?} {plan}");
        return;
    }
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{args:?} {plan}");
    assert_eq!(tests[0]["test_file"], TEST);
    assert_eq!(tests[0]["confidence"], "low");
    let reason = &tests[0]["reasons"][0];
    assert_eq!(reason["changed_file"], changed, "{args:?} {plan}");
    assert_eq!(
        reason["via"].as_array().unwrap().last().unwrap(),
        "playwright-setup"
    );
    if args.contains(&"--diff") {
        assert_eq!(reason["path"], json!([changed, "birch/start.ts", TEST]));
        assert_eq!(reason["via"][0], "deleted-dependency");
    }
}

#[test]
fn changed_playwright_manual_storage_deletion() {
    let copy = saved_fixture::materialize_path(&fixture("lark-projects"));
    let root = copy.path();
    git_init(root);
    let changed = "feather/common.json";
    std::fs::remove_file(root.join(changed)).unwrap();
    for mut args in [
        vec!["tests", "plan"],
        vec!["tests", "plan", "playwright"],
        vec!["tests", "plan", "playwright", "--direct-test-owner"],
        vec!["impacted-checks"],
    ] {
        if args[0] != "impacted-checks" {
            args.push("--changed-file");
        }
        args.extend([
            changed,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{args:?} {output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let seed = "feather/e2e/seed.spec.ts";
        let wren = "feather/e2e/wren.spec.ts";
        if args[0] == "impacted-checks" {
            let mut files = report["checks"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|check| check["files"].as_array().unwrap())
                .map(|file| file.as_str().unwrap())
                .collect::<Vec<_>>();
            files.sort_unstable();
            assert_eq!(files, [seed, wren], "{report}");
            continue;
        }
        let tests = report["selected_tests"].as_array().unwrap();
        let direct = args.contains(&"--direct-test-owner");
        assert_eq!(tests.len(), if direct { 1 } else { 2 }, "{args:?} {report}");
        assert_eq!(tests[0]["test_file"], seed, "{report}");
        assert_eq!(tests[0]["confidence"], "high");
        if !direct {
            assert_eq!(tests[1]["test_file"], wren, "{report}");
            assert_eq!(tests[1]["confidence"], "low");
        }
        if direct {
            assert_eq!(report["warnings"], json!([]), "{report}");
            continue;
        }
        assert_eq!(report["warnings"].as_array().unwrap().len(), 1, "{report}");
        assert_eq!(report["warnings"][0]["type"], "playwright-storage-state-unresolved");
    }
}

#[test]
fn changed_playwright_overlapping_consumers_share_nested_ownership() {
    let root = fixture("mallard-storage");
    let output = run(&[
        "tests",
        "impact",
        "amber.json",
        "overlap.config.ts",
        "--config",
        "overlap.yml",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = report["selected_tests"].as_array().unwrap();
    // The confirmed pond owner displaces both parent projects. The
    // unresolved reef matcher cannot prove that same exclusion.
    let mut files = tests
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "e2e/getter.spec.ts",
            "e2e/plain.spec.ts",
            "e2e/reef/specs/fallback.spec.ts",
            "e2e/shared.spec.ts",
        ],
        "{report}"
    );
    for test in tests {
        assert_eq!(test["confidence"], "low", "{report}");
        let mut inputs = test["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reason| reason["changed_file"].as_str().unwrap())
            .collect::<Vec<_>>();
        inputs.sort_unstable();
        assert_eq!(inputs, ["amber.json", "overlap.config.ts"], "{report}");
    }
}

#[test]
fn changed_playwright_setup_entrypoints() {
    let root = fixture("pipit-setup");
    for entry in ["birch/label.ts", "birch/label.ts#announce"] {
        for mut args in [
            vec!["tests", "plan", "--entrypoint", entry],
            vec!["tests", "impact", entry],
        ] {
            if entry.contains('#') {
                args.push("--symbols");
            }
            assert_consumer(&root, &args, entry);
        }
    }
}

fn check_planners(root: &Path, input: &[&str], changed: &str) {
    for mut args in [
        vec!["tests", "plan", "--full-suite-threshold=off"],
        vec!["tests", "plan", "playwright", "--full-suite-threshold=off"],
        vec!["impacted-checks"],
    ] {
        args.extend_from_slice(input);
        assert_consumer(root, &args, changed);
    }
}

fn setup_copy(directory_unknown: bool) -> tempfile::TempDir {
    let source = fixture("pipit-setup");
    let copy = saved_fixture::materialize_path(&source);
    if directory_unknown {
        // No catalog entries. Only an implicit budget may expand for the
        // plausible project target outside the discovered directory.
        for (from, to) in [
            ("directory-config.ts", "birch/playwright.config.ts"),
            ("birch.yml", ".no-mistakes.yml"),
        ] {
            std::fs::copy(source.parent().unwrap().join(from), copy.path().join(to)).unwrap();
        }
    }
    copy
}

#[test]
fn changed_playwright_setup_deleted_helper() {
    for directory_unknown in [false, true] {
        let copy = setup_copy(directory_unknown);
        let root = copy.path();
        std::fs::remove_file(root.join("birch/label.ts")).unwrap();
        check_planners(
            root,
            &["--diff", root.join("delete.diff").to_str().unwrap()],
            "birch/label.ts",
        );
    }
}

#[test]
fn changed_playwright_setup_lockfile() {
    let source = fixture("pipit-setup");
    for directory_unknown in [false, true] {
        let copy = setup_copy(directory_unknown);
        let root = copy.path();
        git_init(root);
        std::fs::copy(
            source.parent().unwrap().join("after-pnpm-lock.yaml"),
            root.join("pnpm-lock.yaml"),
        )
        .unwrap();
        git_commit(root, "Bump the birch setup dependency");
        check_planners(
            root,
            &["--base", "HEAD~1", "--head", "HEAD"],
            "pnpm-lock.yaml",
        );
    }
}
