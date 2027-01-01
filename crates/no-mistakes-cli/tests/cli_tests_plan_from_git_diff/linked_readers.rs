use super::{copy_dir_all, fixture_dir, report, symlink};

#[test]
fn retargeted_directory_selects_readers_and_keeps_file_edges() {
    for (case, runner, target, file, expected) in [
        (
            "meta",
            "vitest",
            "real",
            "input.ts",
            &["reader.test.ts"][..],
        ),
        (
            "glob",
            "vitest",
            "real",
            "input.json",
            &["reader.test.ts", "wild.test.ts"],
        ),
        (
            "directory",
            "vitest",
            "real",
            "input.json",
            &["reader.test.ts"],
        ),
        ("literal", "vitest", "real", "input.ts", &["reader.test.ts"]),
        (
            "ruby",
            "rails",
            "real",
            "input.rb",
            &["test/reader_test.rb"],
        ),
        ("python", "python", "data", "price.txt", &["test_price.py"]),
        (
            "go",
            "go",
            "data",
            "price.txt",
            &["directory_test.go", "price_test.go"],
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/{case}")),
            root.path(),
        );
        symlink(target, root.path().join("alias")).unwrap();
        for changed in ["alias", &format!("{target}/{file}")] {
            let plan = report(
                root.path(),
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &["--changed-file", changed],
            );
            assert_eq!(plan["fallback_triggered"], false, "{case}: {plan}");
            let mut selected: Vec<_> = plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect();
            selected.sort_unstable();
            assert_eq!(selected, expected, "{case} {changed}: {plan}");
        }
    }
}

#[test]
fn retargeted_directory_glob_tracks_each_link() {
    let root = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/retarget/nested"), root.path());
    symlink("outer", root.path().join("alias")).unwrap();
    symlink("../real", root.path().join("outer/inner")).unwrap();
    for changed in ["alias", "outer/inner", "real/input.ts"] {
        let plan = report(
            root.path(),
            &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "reader.test.ts",
            "{plan}"
        );
    }
}

#[test]
fn link_only_selects_each_resource_and_import_reader() {
    // Each resource variant has its own reader so no other read can mask a missing edge.
    for (case, runner, expected) in [
        (
            "resources",
            "vitest",
            &[
                "directory.test.ts",
                "emitted.test.ts",
                "exact.test.ts",
                "first.test.ts",
                "glob.test.ts",
                "html.test.ts",
            ][..],
        ),
        (
            "missing",
            "vitest",
            &[
                "directory.test.ts",
                "exact.test.ts",
                "glob.test.ts",
                "import.test.ts",
                "spawn.test.ts",
                "static.test.ts",
                "wild.test.ts",
            ],
        ),
        ("imports", "vitest", &["spawn.test.ts", "static.test.ts"]),
        ("imports", "python", &["test_import.py"]),
        ("imports", "go", &["import_test.go"]),
        ("workflow", "vitest", &["workflow.test.ts"]),
        ("action", "vitest", &["workflow.test.ts"]),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(
            &fixture_dir(&format!("linked-target/retarget/{case}")),
            root.path(),
        );
        symlink("real", root.path().join("alias")).unwrap();
        let plan = report(
            root.path(),
            &["tests", "plan", runner, "--full-suite-threshold", "off"],
            &["--changed-file", "alias"],
        );
        assert_eq!(plan["fallback_triggered"], false, "{case}: {plan}");
        let mut selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        selected.sort_unstable();
        assert_eq!(selected, expected, "{case} {runner}: {plan}");
    }
}

#[test]
fn empty_destination_keeps_directory_and_pattern_readers() {
    let root = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/retarget/missing"), root.path());
    let empty = tempfile::Builder::new()
        .prefix("empty")
        .tempdir_in(root.path())
        .unwrap();
    symlink(empty.path(), root.path().join("alias")).unwrap();
    let plan = report(
        root.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "alias"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    for reader in [
        "directory.test.ts",
        "glob.test.ts",
        "import.test.ts",
        "wild.test.ts",
    ] {
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == reader),
            "{reader}: {plan}"
        );
    }
}

#[test]
fn native_directory_inputs_select_link_and_backing_file() {
    for (case, runner, file, expected) in [
        (
            "retarget/audit/cargo",
            "cargo",
            "nested/item.json",
            "tests/include.rs",
        ),
        (
            "native-inputs/build-read",
            "cargo",
            "data.txt",
            "tests/build_test.rs",
        ),
        (
            "native-inputs/build-fs",
            "cargo",
            "data.txt",
            "tests/build_test.rs",
        ),
        (
            "native-inputs/rerun",
            "cargo",
            "data.txt",
            "tests/build_test.rs",
        ),
        (
            "retarget/audit/package-data",
            "python",
            "price.txt",
            "test_pkg.py",
        ),
        (
            "native-inputs/testpaths",
            "python",
            "test_item.py",
            "real/test_item.py",
        ),
        (
            "native-inputs/testpaths-child",
            "python",
            "test_item.py",
            "real/test_item.py",
        ),
        (
            "native-inputs/testpaths-prefix",
            "python",
            "test_item.py",
            "real/test_item.py",
        ),
        (
            "native-inputs/Content",
            "dotnet",
            "item.txt",
            "tests/ReaderTests.cs",
        ),
        (
            "native-inputs/None",
            "dotnet",
            "item.txt",
            "tests/ReaderTests.cs",
        ),
        (
            "native-inputs/Compile",
            "dotnet",
            "item.cs",
            "tests/ReaderTests.cs",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture_dir(&format!("linked-target/{case}")), root.path());
        symlink("real", root.path().join("alias")).unwrap();
        let diff = fixture_dir("linked-target/native-inputs/link.diff");
        for change in [
            ["--diff", diff.to_str().unwrap()],
            ["--changed-file", &format!("real/{file}")],
        ] {
            let plan = report(
                root.path(),
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &change,
            );
            let selected: Vec<_> = plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| t["kind"] != "support")
                .map(|t| t["test_file"].as_str().unwrap())
                .collect();
            assert_eq!(selected, [expected], "{case} {change:?}: {plan}");
        }
    }
}

#[test]
fn native_directory_inputs_keep_globs_after_last_match_disappears() {
    for kind in ["Compile", "Content", "None"] {
        let root = tempfile::tempdir().unwrap();
        let fixture = fixture_dir(&format!("linked-target/native-inputs/{kind}"));
        copy_dir_all(&fixture.join("tests"), &root.path().join("tests"));
        let config = ".no-mistakes.yml";
        std::fs::copy(fixture.join(config), root.path().join(config)).unwrap();
        // The destination contains a file of the wrong extension for this item.
        let other = if kind == "Compile" {
            "Content"
        } else {
            "Compile"
        };
        let files = fixture_dir(&format!("linked-target/native-inputs/{other}/real"));
        copy_dir_all(&files, &root.path().join("real"));
        symlink("real", root.path().join("alias")).unwrap();
        let diff = fixture_dir("linked-target/native-inputs/link.diff");
        let plan = report(
            root.path(),
            &["tests", "plan", "dotnet", "--full-suite-threshold", "off"],
            &["--diff", diff.to_str().unwrap()],
        );
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == "tests/ReaderTests.cs"),
            "{kind}: {plan}"
        );
    }
}
