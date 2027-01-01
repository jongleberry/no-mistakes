use super::{bin, copy_dir_all, fixture_dir, git_commit_all, report, setup_git_repo, symlink};

fn selected_files(plan: &serde_json::Value) -> Vec<&str> {
    let mut selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    selected
}

#[test]
fn runner_discovery_follows_links_only_where_each_tool_does() {
    for (case, runner, link_target, link_name, changes, expected, expected_arg) in [
        (
            "vitest-include",
            "vitest",
            "real",
            "alias",
            &["alias", "real/reader.test.ts", "real/input.ts"][..],
            &["real/reader.test.ts"][..],
            "alias/reader.test.ts",
        ),
        (
            "jest-roots",
            "jest",
            "real",
            "alias",
            &["alias", "real/reader.test.js", "real/input.js"][..],
            &["real/reader.test.js"][..],
            "alias/reader.test.js",
        ),
        (
            "playwright-testdir",
            "playwright",
            "real",
            "alias",
            &["alias", "real/reader.spec.ts", "real/input.ts"][..],
            &["real/reader.spec.ts"][..],
            "alias/reader\\.spec\\.ts",
        ),
        (
            "playwright-testdir-sub",
            "playwright",
            "real",
            "alias",
            &["alias", "real/sub/reader.spec.ts", "real/sub/input.ts"][..],
            &["real/sub/reader.spec.ts"][..],
            "alias/sub/reader\\.spec\\.ts",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/js-links/{case}")),
            root.path(),
        );
        symlink(link_target, root.path().join(link_name)).unwrap();
        for changed in changes {
            let plan = report(
                root.path(),
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(
                plan["fallback_triggered"], false,
                "{case} {changed}: {plan}"
            );
            assert_eq!(selected_files(&plan), expected, "{case} {changed}: {plan}");
            let args = plan["selected_tests"][0]["targets"][0]["runner_args"]
                .as_array()
                .unwrap();
            assert!(
                args.iter().any(|arg| arg.as_str() == Some(expected_arg)),
                "{case} {changed}: expected runner arg {expected_arg} in {args:?}"
            );
            if matches!(runner, "vitest" | "jest") {
                let execution_targets = plan["execution_targets"].as_array().unwrap();
                assert_eq!(execution_targets.len(), 1, "{case} {changed}: {plan}");
                assert_eq!(
                    execution_targets[0]["test_files"],
                    serde_json::json!([expected_arg]),
                    "{case} {changed}: {plan}"
                );
            }
            if *changed == link_name {
                let via = plan["selected_tests"][0]["reasons"][0]["via"]
                    .as_array()
                    .unwrap();
                assert!(
                    via.iter().any(|v| v.as_str() == Some("resource"))
                        && via.iter().all(|v| v.as_str() != Some("vitest-setup")),
                    "{case} {changed}: expected resource via without vitest-setup in {via:?}"
                );
            }
        }
    }
}

#[test]
fn nested_symlinks_inside_jest_roots_and_playwright_testdir_stay_skipped() {
    for (case, runner, link_target, link_path, changed) in [
        (
            "jest-nested-skip",
            "jest",
            "real",
            "alias",
            "real/reader.test.js",
        ),
        (
            "playwright-nested-skip",
            "playwright",
            "../real",
            "tests/alias",
            "real/reader.spec.ts",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/js-links/{case}")),
            root.path(),
        );
        symlink(link_target, root.path().join(link_path)).unwrap();
        let plan = report(
            root.path(),
            &["tests", "plan", runner, "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        assert_eq!(plan["fallback_triggered"], false, "{case}: {plan}");
        assert_eq!(selected_files(&plan), Vec::<&str>::new(), "{case}: {plan}");
    }
}

#[test]
fn workspace_globs_through_directory_links_select_importers() {
    for (case, link_target, link_path, target_file) in [
        ("pnpm-workspace", "real", "alias", "real/pkg/index.js"),
        (
            "pnpm-pkg-link",
            "../real-pkg",
            "packages/pkg",
            "real-pkg/index.js",
        ),
        ("npm-workspace", "real", "alias", "real/pkg/index.js"),
        (
            "npm-pkg-link",
            "../real-pkg",
            "packages/pkg",
            "real-pkg/index.js",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/js-links/{case}")),
            root.path(),
        );
        symlink(link_target, root.path().join(link_path)).unwrap();
        for changed in [link_path, target_file] {
            let plan = report(
                root.path(),
                &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(
                plan["fallback_triggered"], false,
                "{case} {changed}: {plan}"
            );
            assert_eq!(
                selected_files(&plan),
                ["reader.test.ts"],
                "{case} {changed}: {plan}"
            );
        }
    }
}

#[test]
fn tsconfig_include_files_extends_and_references_track_directory_links() {
    for (case, changes) in [
        ("tsconfig-include", &["alias", "real/shared.ts"][..]),
        ("tsconfig-files", &["alias", "real/shared.ts"][..]),
        ("tsconfig-extends", &["alias", "shared.ts"][..]),
        ("tsconfig-refs", &["alias", "real/shared.ts"][..]),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/js-links/{case}")),
            root.path(),
        );
        symlink("real", root.path().join("alias")).unwrap();
        for changed in changes {
            let plan = report(
                root.path(),
                &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(
                plan["fallback_triggered"], false,
                "{case} {changed}: {plan}"
            );
            assert_eq!(
                selected_files(&plan),
                ["reader.test.ts"],
                "{case} {changed}: {plan}"
            );
            let warnings = plan["warnings"].as_array().unwrap();
            assert!(
                warnings
                    .iter()
                    .all(|w| w["type"] != "tsconfig-invalid-reference"),
                "{case} {changed}: unexpected tsconfig warning in {plan}"
            );
        }
    }
}

#[test]
fn vitest_retarget_linked_emits_one_scoped_execution_target() {
    let root = tempfile::tempdir().unwrap();
    copy_dir_all(
        &fixture_dir("linked-target/retarget/js-links/vitest-retarget-linked"),
        root.path(),
    );
    let link = root.path().join("packages/linked");
    symlink("../real-a", &link).unwrap();
    setup_git_repo(root.path());
    std::fs::remove_file(&link).unwrap();
    symlink("../real-b", &link).unwrap();
    git_commit_all(root.path(), "retarget linked package");

    let output = std::process::Command::new(bin())
        .current_dir(root.path())
        .args([
            "tests", "plan", "vitest", "--base", "HEAD~1", "--root", ".", "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "real-b/src/index.test.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["targets"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["runner_args"],
        serde_json::json!([
            "--config",
            "vitest.config.ts",
            "packages/linked/src/index.test.ts"
        ]),
        "{plan}"
    );
    assert_eq!(
        plan["execution_targets"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["execution_targets"][0]["runner_args"],
        serde_json::json!(["--config", "vitest.config.ts"]),
        "{plan}"
    );
    assert_eq!(
        plan["execution_targets"][0]["test_files"],
        serde_json::json!(["packages/linked/src/index.test.ts"]),
        "{plan}"
    );

    let commands = std::process::Command::new(bin())
        .current_dir(root.path())
        .args([
            "tests", "plan", "vitest", "--base", "HEAD~1", "--root", ".", "--format", "commands",
        ])
        .output()
        .unwrap();
    assert!(commands.status.success(), "{commands:?}");
    assert_eq!(
        String::from_utf8(commands.stdout).unwrap().trim(),
        "vitest --config vitest.config.ts packages/linked/src/index.test.ts"
    );
}

#[test]
fn linked_roots_belong_to_their_runner_project() {
    for (runner, file) in [("jest", "reader.test.js"), ("playwright", "reader.spec.ts")] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!(
                "linked-target/retarget/js-links/{runner}-projects"
            )),
            root.path(),
        );
        for link in ["alias", "other"] {
            symlink("real", root.path().join(link)).unwrap();
        }
        let real = format!("real/{file}");
        for changed in ["alias", "other", &real] {
            let plan = report(
                root.path(),
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
            assert_eq!(selected_files(&plan), [real.as_str()], "{changed}: {plan}");
            if changed != real {
                let reasons = plan["selected_tests"][0]["reasons"].as_array().unwrap();
                assert!(
                    reasons.iter().any(|reason| reason["path"][0] == changed),
                    "{plan}"
                );
            }
            let targets = plan["selected_tests"][0]["targets"].as_array().unwrap();
            let groups = plan["execution_targets"].as_array().unwrap();
            assert_eq!(targets.len(), 3, "{plan}");
            assert_eq!(groups.len(), 3, "{plan}");
            for (name, dir) in [("linked", "alias"), ("direct", "real"), ("second", "other")] {
                let path = format!("{dir}/{file}");
                let selector = if runner == "playwright" {
                    path.replace('.', "\\.")
                } else {
                    path.clone()
                };
                let target = targets.iter().find(|t| t["project"] == name).unwrap();
                assert!(
                    target["runner_args"]
                        .as_array()
                        .unwrap()
                        .contains(&selector.into()),
                    "{plan}"
                );
                let group = groups.iter().find(|t| t["project"] == name).unwrap();
                assert_eq!(group["test_files"], serde_json::json!([path]), "{plan}");
            }
        }
    }
}

#[test]
fn playwright_execution_files_are_literal_for_colliding_and_linked_paths() {
    let root = tempfile::tempdir().unwrap();
    copy_dir_all(
        &fixture_dir("linked-target/retarget/js-links/playwright-collisions"),
        root.path(),
    );
    symlink("real", root.path().join("alias")).unwrap();
    for changes in [
        &["--changed-file", "auth.test.js"][..],
        &[
            "--changed-file",
            "auth.test.js",
            "--changed-file",
            "oauth.test.js",
            "--changed-file",
            "real/.$(a)[b].test.js",
        ],
    ] {
        let plan = report(
            root.path(),
            &[
                "tests",
                "plan",
                "playwright",
                "--full-suite-threshold",
                "off",
            ],
            changes,
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let selected = selected_files(&plan);
        assert_eq!(selected.len(), changes.len() / 2, "{plan}");
        for file in selected {
            assert!(root.path().join(file).is_file(), "{file}");
        }
        let auth = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|test| test["test_file"] == "auth.test.js")
            .unwrap();
        assert!(
            auth["targets"][0]["runner_args"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(r"/auth\.test\.js$")),
            "{plan}"
        );
        let mut files = Vec::new();
        for group in plan["execution_targets"].as_array().unwrap() {
            for entry in group["test_files"].as_array().unwrap() {
                let file = entry.as_str().unwrap();
                assert!(root.path().join(file).is_file(), "{file}");
                files.push(file);
            }
        }
        files.sort_unstable();
        if changes.len() == 2 {
            assert_eq!(files, ["auth.test.js"]);
        } else {
            assert_eq!(
                files,
                [
                    "alias/.$(a)[b].test.js",
                    "auth.test.js",
                    "oauth.test.js",
                    "real/.$(a)[b].test.js"
                ]
            );
        }
    }
}

#[test]
fn sibling_routes_select_only_the_importer_through_the_matching_link() {
    for (case, target) in [
        ("sibling-include", "real/shared.ts"),
        ("sibling-workspace", "real/pkg/index.js"),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/js-links/{case}")),
            root.path(),
        );
        symlink("container", root.path().join("outer")).unwrap();
        for sibling in ["b", "c"] {
            symlink("../real", root.path().join("container").join(sibling)).unwrap();
        }
        for changed in ["container/c", "outer", target] {
            let plan = report(
                root.path(),
                &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(
                plan["fallback_triggered"], false,
                "{case} {changed}: {plan}"
            );
            assert_eq!(
                selected_files(&plan),
                ["reader.test.ts"],
                "{case} {changed}: {plan}"
            );
        }
    }
}
