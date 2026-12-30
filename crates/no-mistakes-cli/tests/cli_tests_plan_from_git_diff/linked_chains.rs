use super::{copy_dir_all, fixture_dir, git_commit_all, json, report, setup_git_repo, symlink};

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/chains"), dir.path());
    for (target, name) in [
        ("../../packages/shared", "apps/web/shared"),
        ("../../fixtures", "packages/shared/fixtures"),
        (".", "back"),
        (".", "again"),
        ("other.py", "item.py"),
    ] {
        symlink(target, dir.path().join(name)).unwrap();
    }
    dir
}

#[test]
fn linked_chains_match_triggers_and_resources_without_expanding_changes() {
    let dir = project();
    for (name, reason) in [
        ("project", "web project dependency changed"),
        ("named", "named trigger changed"),
        ("nx", "nx trigger changed"),
        ("turbo", "turbo trigger changed"),
        ("repeated", "repeated trigger changed"),
        ("read", ""),
        ("ignore", ""),
    ] {
        let changed = format!("fixtures/{name}.json");
        let plan = report(
            dir.path(),
            &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
            &["--changed-file", &changed],
        );
        assert_eq!(plan["changed_files"], json!([changed]), "{plan}");
        // The one changed file is outside the configured web project.
        assert_eq!(plan["inventory"]["sources"]["explicit_inputs"], 1, "{plan}");
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        assert_eq!(plan["fallback_triggered"], !reason.is_empty(), "{plan}");
        if !reason.is_empty() {
            assert_eq!(plan["fallback_reason"], format!("{reason}: {changed}"));
        }
        let selected = plan["selected_tests"].as_array().unwrap();
        let files: Vec<_> = selected.iter().map(|test| &test["test_file"]).collect();
        if name == "ignore" {
            assert_eq!(files, ["control.test.ts"], "{plan}");
        } else {
            assert_eq!(files, ["control.test.ts", "read.test.ts"], "{plan}");
        }
        if name == "read" {
            assert_eq!(selected[1]["reasons"][0]["via"], json!(["resource"]));
            assert_eq!(
                selected[1]["reasons"][0]["path"],
                json!([changed, "read.test.ts"])
            );
        }
    }
}

#[test]
fn linked_chains_regular_package_shadows_file_link() {
    let dir = project();
    for (changed, expected) in [
        ("other.py", json!(["test_control.py"])),
        (
            "item/__init__.py",
            json!(["test_dynamic.py", "test_patch.py", "test_static.py"]),
        ),
    ] {
        let plan = report(
            dir.path(),
            &["tests", "plan", "python", "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| &test["test_file"])
            .collect();
        assert_eq!(json!(files), expected, "{plan}");
    }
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
    assert_eq!(
        edited["selected_tests"][0]["test_file"], "app.test.ts",
        "{edited}"
    );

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
    assert_eq!(
        retargeted["selected_tests"][0]["test_file"], "app.test.ts",
        "{retargeted}"
    );
}
