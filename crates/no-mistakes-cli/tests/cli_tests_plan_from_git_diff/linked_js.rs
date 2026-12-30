use super::{copy_dir_all, fixture_dir, report, symlink};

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
