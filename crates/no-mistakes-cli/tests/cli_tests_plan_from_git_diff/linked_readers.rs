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
