use super::{copy_dir_all, fixture_dir, json, report, symlink};
use std::path::Path;

#[test]
fn linked_directory_path_parity_ts() {
    let fixture = fixture_dir("linked-target/paths");
    let project = |name: &str| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture.join("common"), dir.path());
        copy_dir_all(&fixture.join(name), dir.path());
        dir
    };
    let direct = project("src");
    let linked = project("alias");
    symlink("src", linked.path().join("alias")).unwrap();

    for (file, count, edge) in [
        ("spawn.js", 1, "process"),
        ("exec.js", 1, "process"),
        ("fork.js", 1, "process"),
        ("server.js", 1, "process"),
        ("setup.js", 8, "vitest-setup"),
        ("workflow.js", 1, "workflow-run"),
        ("actions/local/action.yml", 1, "workflow-uses"),
        ("doc.txt", 1, "md"),
        ("app/admin/page.tsx", 1, "route"),
        ("route.js", 1, "dependency"),
        ("trigger.txt", 8, "dependency configuration"),
        ("price.txt", 1, "resource"),
    ] {
        let changed = format!("src/{file}");
        let selection = |root: &Path| {
            let plan = report(
                root,
                &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
                &["--changed-file", &changed],
            );
            assert_eq!(plan["changed_files"], json!([changed]), "{plan}");
            assert_eq!(plan["fallback_triggered"], file == "trigger.txt", "{plan}");
            let selected = plan["selected_tests"].as_array().unwrap();
            assert_eq!(selected.len(), count, "{plan}");
            for test in selected {
                let reason = &test["reasons"][0];
                assert_eq!(reason["changed_file"], changed, "{plan}");
                assert_eq!(reason["via"][0], edge, "{plan}");
            }
            selected
                .iter()
                .map(|t| t["test_file"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(selection(direct.path()), selection(linked.path()), "{file}");
    }
}

#[test]
fn linked_chains_match_triggers_and_resources_ts() {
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
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        assert_eq!(plan["fallback_triggered"], !reason.is_empty(), "{plan}");
        if !reason.is_empty() {
            assert_eq!(plan["fallback_reason"], format!("{reason}: {changed}"));
        }
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| &test["test_file"])
            .collect();
        if name == "ignore" {
            assert_eq!(files, ["control.test.ts"], "{plan}");
        } else {
            assert_eq!(files, ["control.test.ts", "read.test.ts"], "{plan}");
        }
    }
}

#[test]
fn linked_chains_regular_package_shadows_file_link() {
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
    for (changed, expected) in [(
        "item/__init__.py",
        json!(["test_dynamic.py", "test_patch.py", "test_static.py"]),
    )] {
        let plan = report(
            dir.path(),
            &["tests", "plan", "python", "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        for name in expected.as_array().unwrap() {
            assert!(files.contains(&name.as_str().unwrap()), "{plan}");
        }
    }
}

#[test]
fn linked_directory_go_and_without_manifest() {
    for remove_manifest in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture_dir("linked-target/native"), dir.path());
        if remove_manifest {
            std::fs::remove_file(dir.path().join("go.mod")).unwrap();
        }
        symlink("src", dir.path().join("alias")).unwrap();
        symlink(".", dir.path().join("back")).unwrap();
        symlink(".", dir.path().join("lib")).unwrap();
        let plan = report(
            dir.path(),
            &["tests", "plan", "go", "--full-suite-threshold", "off"],
            &["--changed-file", "src/price.go"],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "total_test.go",
            "{plan}"
        );
    }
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
fn linked_import_meta_glob_and_resource_kinds() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/glob-and-resources"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();

    let run = |changed: &str| {
        let plan = report(
            dir.path(),
            &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap().to_owned())
            .collect();
        (plan, files)
    };

    let (price_plan, price_files) = run("src/price.ts");
    assert!(
        price_files.contains(&"meta_glob.test.ts".to_owned()),
        "{price_plan}"
    );
    assert!(
        price_files.contains(&"resources.test.ts".to_owned()),
        "{price_plan}"
    );

    let (skip_plan, skip_files) = run("src/skip.ts");
    assert!(
        !skip_files.contains(&"meta_glob.test.ts".to_owned()),
        "{skip_plan}"
    );

    let (data_plan, data_files) = run("src/data.json");
    assert!(
        data_files.contains(&"resources.test.ts".to_owned()),
        "{data_plan}"
    );
}
