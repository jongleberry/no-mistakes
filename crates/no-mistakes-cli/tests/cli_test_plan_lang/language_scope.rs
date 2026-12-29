use super::{fixture, query, DEFAULT};

#[test]
fn unconfigured_language_reports_setting() {
    let root = fixture("issue-9926");
    let links = query(
        &root,
        DEFAULT,
        &[
            "dependents",
            "a.py",
            "--relationship",
            "md",
            "--format",
            "json",
        ],
    );
    assert!(!links.contains("unconfigured-language"), "{links}");
    for args in [
        &["dependents", "a.py", "--format", "json"][..],
        &[
            "dependents",
            "a.py",
            "--relationship",
            "http",
            "--format",
            "json",
        ],
        &["dependencies", "b.py", "--format", "json"],
        &["impacted-checks", "a.py", "--format", "json"],
        &[
            "tests",
            "plan",
            "python",
            "--changed-file",
            "a.py",
            "--format",
            "json",
        ],
    ] {
        let output = query(&root, DEFAULT, args);
        assert!(output.contains("unconfigured-language"), "{output}");
        assert!(output.contains("tests.python.packages"), "{output}");
    }
    let root = root.join("mixed");
    for args in [
        &["impacted-checks", "excluded/src/lib.rs", "--format", "json"][..],
        &[
            "tests",
            "plan",
            "cargo",
            "--changed-file",
            "excluded/src/lib.rs",
            "--format",
            "json",
        ],
    ] {
        let report = query(&root, DEFAULT, args);
        assert!(
            report.contains("unconfigured-language") && report.contains("tests.rust.packages"),
            "{report}"
        );
    }
    for (file, setting) in [
        ("other.py", "tests.python.packages"),
        ("other.go", "tests.go.modules"),
        ("included/nested/file.go", "tests.go.modules"),
        ("other.rb", "tests.rails.apps"),
        ("other.php", "tests.php.apps"),
        ("included/a.py", ""),
    ] {
        let output = query(&root, DEFAULT, &["dependents", file, "--format", "json"]);
        assert_eq!(
            output.contains("unconfigured-language"),
            !setting.is_empty(),
            "{output}"
        );
        assert!(output.contains(setting), "{output}");
    }
}

#[test]
fn rust_scope_tracks_workspace_members_and_active_discovery() {
    let root = fixture("issue-9926").join("mixed");
    let file = "enabled/src/lib.rs";
    let checks = ["impacted-checks", file, "--format", "json"];
    let mixed = query(&root, "frameworks.yml", &checks);
    assert!(
        mixed.contains("\"fallback_triggered\":true") && !mixed.contains("unconfigured-language"),
        "{mixed}"
    );
    let plan = ["tests", "plan", "--full-suite-threshold=off", "--changed-file", file, "--format", "json"];
    let cargo = [
        "tests",
        "plan", "cargo",
        "--full-suite-threshold=off",
        "--changed-file",
        file,
        "--format",
        "json",
    ];
    for command in [&checks[..], &plan[..], &cargo[..]] {
        let covered = query(&root, "workspace.yml", command);
        assert!(!covered.contains("unconfigured-language"), "{covered}");
        let automatic = query(&root, "automatic.yml", command);
        assert_eq!(
            automatic.contains("unconfigured-language"),
            command != cargo,
            "{automatic}"
        );
        if command == cargo {
            assert!(automatic.contains("cargo package fallback"), "{automatic}");
        }
    }
}

#[test]
fn unconfigured_language_follows_the_active_graph_and_cargo_owners() {
    let root = fixture("issue-10078");
    let check = |config, args: &[&str], setting: Option<&str>| {
        let report = query(&root, config, args);
        assert_eq!(
            report.matches("unconfigured-language").count(),
            usize::from(setting.is_some()),
            "{report}"
        );
        if let Some(setting) = setting {
            assert!(report.contains(setting), "{report}");
        }
    };
    for (file, gap) in [
        ("excluded/src/lib.rs", Some("tests.rust.packages")),
        ("enabled/src/lib.rs", None),
    ] {
        check(DEFAULT, &["dependents", file, "--format", "json"], gap);
    }
    // Cargo also discovers the excluded crate through its own manifest.
    for (file, gap) in [
        ("loose.rs", Some("tests.rust.packages")),
        ("enabled/src/lib.rs", None),
        ("excluded/src/lib.rs", None),
    ] {
        check(
            "automatic.yml",
            &["impacted-checks", file, "--format", "json"],
            gap,
        );
        check(
            "automatic.yml",
            &[
                "tests",
                "plan",
                "cargo",
                "--changed-file",
                file,
                "--format",
                "json",
            ],
            gap,
        );
    }
    for (file, gap) in [
        ("excluded/other.py", Some("tests.python.packages")),
        ("enabled/helper.py", None),
    ] {
        check(
            DEFAULT,
            &[
                "impacted-checks",
                "--generic-only",
                file,
                "--format",
                "json",
            ],
            gap,
        );
    }
}

#[test]
fn automatic_cargo_coverage_follows_compiled_files() {
    let workspace = fixture("cargo-shared-coverage");
    let standalone = fixture("cargo-standalone-coverage");
    for (root, file, warns) in [
        (&workspace, "shared/util.rs", false),
        (&workspace, "shared/included.rs", false),
        (&workspace, "shared/leaf.rs", false),
        (&workspace, "shared/both.rs", false),
        (&workspace, "shared/unused.rs", true),
        (&standalone, "member/src/lib.rs", false),
    ] {
        for args in [
            &["impacted-checks", file, "--format", "json"][..],
            &[
                "tests",
                "plan",
                "cargo",
                "--changed-file",
                file,
                "--format",
                "json",
            ],
        ] {
            let report = query(root, DEFAULT, args);
            assert_eq!(
                report.contains("unconfigured-language"),
                warns,
                "{args:?}: {report}"
            );
        }
    }
}

#[test]
fn workspace_member_can_compile_a_file_in_an_excluded_crate() {
    let root = fixture("issue-10078");
    let file = "excluded/src/helper.rs";
    for args in [
        &["dependents", file, "--format", "json"][..],
        &["impacted-checks", file, "--format", "json"],
        &[
            "tests",
            "plan",
            "cargo",
            "--changed-file",
            file,
            "--format",
            "json",
        ],
    ] {
        let report = query(&root, DEFAULT, args);
        assert!(
            !report.contains("unconfigured-language"),
            "{args:?}: {report}"
        );
    }
}
