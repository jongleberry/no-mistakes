use std::path::PathBuf;
use std::process::Command;

#[test]
fn type_import_uses_the_declaration_beside_javascript() {
    for (case, target) in [("birch-ink", "ink.d.ts"), ("birch-ink-clean", "ink.js")] {
        let root = crate::common::fixture(case);
        let report = |args: &[&str]| {
            let mut command = args.to_vec();
            command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
            let output = crate::common::run(&command);
            assert!(output.status.success(), "{case}: {output:?}");
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
        };
        let resolved = report(&["resolve-check", "ink.test.ts"]);
        assert_eq!(resolved["imports"][0]["resolved"], target);
        let readers = report(&["importers", target]);
        assert_eq!(
            readers["directImporters"],
            serde_json::json!(["ink.test.ts"])
        );
        let plan = report(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            target,
        ]);
        assert_eq!(plan["selected_tests"][0]["test_file"], "ink.test.ts");
    }
}

#[test]
fn jsx_type_import_prefers_sibling_tsx_over_declaration() {
    for (case, target) in [
        ("jsx-type-tsx-sibling", "widget.tsx"),
        ("jsx-type-tsx-sibling-clean", "widget.jsx"),
    ] {
        let root = crate::common::fixture(case);
        let report = |args: &[&str]| {
            let mut command = args.to_vec();
            command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
            let output = crate::common::run(&command);
            assert!(output.status.success(), "{case}: {output:?}");
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
        };
        let resolved = report(&["resolve-check", "widget.test.ts"]);
        assert_eq!(resolved["imports"][0]["resolved"], target);
        let readers = report(&["importers", target]);
        assert_eq!(
            readers["directImporters"],
            serde_json::json!(["widget.test.ts"])
        );
        let plan = report(&[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            target,
        ]);
        assert_eq!(plan["selected_tests"][0]["test_file"], "widget.test.ts");
    }
}

#[test]
fn extends_dot_and_base_file_fixtures_resolve_expected_targets() {
    let fixtures = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../no-mistakes/fixtures/ts-resolver"),
    );
    let report = |root: &std::path::Path, args: &[&str]| {
        let mut command = args.to_vec();
        command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        let output = crate::common::run(&command);
        assert!(output.status.success(), "{}: {output:?}", root.display());
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    for case in [
        "extends-dot-with-sibling-json",
        "extends-dot-with-sibling-json-clean",
    ] {
        let root = fixtures.join(case);
        for (file, tsconfig, target) in [
            ("workspace/app/main.ts", None, "workspace/shared/parent.ts"),
            (
                "workspace/app/main.ts",
                Some("workspace/app/tsconfig.app.json"),
                "workspace/shared/parent.ts",
            ),
            (
                "workspace/self/main.ts",
                Some("workspace/self/tsconfig.app.json"),
                "workspace/shared/self.ts",
            ),
        ] {
            let mut args = vec!["resolve-check", file];
            if let Some(config) = tsconfig {
                args.extend(["--tsconfig", config]);
            }
            let resolved = report(&root, &args);
            assert_eq!(
                resolved["imports"][0]["resolved"], target,
                "{case}: {file} ({tsconfig:?})"
            );
        }
        let readers = report(&root, &["importers", "workspace/shared/parent.ts"]);
        assert_eq!(
            readers["directImporters"],
            serde_json::json!(["workspace/app/main.ts"])
        );
        let plan = report(
            &root,
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                "workspace/shared/parent.ts",
            ],
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"],
            "workspace/app/main.test.ts"
        );
    }
    for case in ["base-file-before-directory", "explicit-base-file"] {
        let root = fixtures.join(case);
        let resolved = report(&root, &["resolve-check", "app/main.ts"]);
        assert_eq!(resolved["imports"][0]["resolved"], "shared/fruit.ts");
        let readers = report(&root, &["importers", "shared/fruit.ts"]);
        assert_eq!(
            readers["directImporters"],
            serde_json::json!(["app/main.ts"])
        );
        let unused = report(&root, &["importers", "other/fruit.ts"]);
        assert_eq!(unused["directImporters"], serde_json::json!([]));
        let plan = report(
            &root,
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                "shared/fruit.ts",
            ],
        );
        assert_eq!(plan["selected_tests"][0]["test_file"], "app/main.test.ts");
    }
}

#[test]
fn dependencies_cli_matches_typescript_paths_precedence() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/paths-precedence"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "dependencies",
            "src/entry.ts",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["files"],
        serde_json::json!([
            {"path":"src/exact.ts","depth":1,"via":["import"],"roles":["compiler","runtime"]},
            {"path":"src/first-tie/value/detail.ts","depth":1,"via":["import"],"roles":["compiler","runtime"]},
            {"path":"src/longest-prefix/pecific/detail.ts","depth":1,"via":["import"],"roles":["compiler","runtime"]},
            {"path":"src/replacement/value.ts","depth":1,"via":["import"],"roles":["compiler","runtime"]},
            {"module":"shadowed/value","depth":1,"via":["import"]}
        ])
    );
}
