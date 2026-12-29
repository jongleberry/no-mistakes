// no-mistakes-disable-file test-correspondence: exercises the compiled CLI against a saved workspace
use crate::gitignore_fixture;
use serde_json::{json, Value};

#[test]
fn json_asset_ordered_alias_failures_and_reverse_patterns() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
    let root = fixture.path();
    let catalog = root.join("catalog");
    std::fs::copy(
        catalog.join("ordered-manifest.txt"),
        catalog.join("package.json"),
    )
    .unwrap();
    let query = |command: &str, file: &str, status: i32| {
        let output = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(root)
            .args([command, file, "--root", ".", "--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(status),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    assert!(!root.join("tsconfig.json").exists());
    let mut reports = serde_json::Map::new();
    for op in ["import", "require"] {
        let file = format!("catalog/{op}.ts");
        std::fs::copy(catalog.join(format!("{op}-review.txt")), root.join(&file)).unwrap();
        let report = query("resolve-check", &file, 1);
        assert_eq!(
            report["unresolved"],
            json!(["#blocked", "#invalid", "#denied/test"])
        );
        for row in report["imports"].as_array().unwrap() {
            match row["specifier"].as_str().unwrap() {
                "#sync" | "#addons" | "#escaped" => {
                    assert_eq!(row["resolved"], "catalog/normalize.ts");
                }
                "@fixture/dual-catalog/specific/x" => {
                    assert_eq!(row["resolved"], "catalog/unrelated.ts");
                }
                _ => assert_eq!(row["status"], "unresolved"),
            }
        }
        reports.insert(op.to_owned(), report);
    }
    let reverse = query("importers", "catalog/normalize.ts", 0);
    assert_eq!(
        reverse["directImporters"],
        json!(["catalog/import.ts", "catalog/require.ts"])
    );
    reports.insert("reverse".to_owned(), reverse);
    insta::assert_snapshot!(
        "ordered_aliases",
        serde_json::to_string_pretty(&reports).unwrap()
    );
}

#[test]
fn json_asset_ordered_url_conversion_cannot_retry_another_entry() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
    let root = fixture.path();
    let catalog = root.join("catalog");
    std::fs::copy(
        catalog.join("url-manifest.txt"),
        catalog.join("package.json"),
    )
    .unwrap();
    std::fs::copy(catalog.join("url-probe.txt"), catalog.join("probe.ts")).unwrap();
    let output = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .args([
            "resolve-check",
            "catalog/probe.ts",
            "--root",
            ".",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["unresolved"],
        json!(["@fixture/dual-catalog", "@fixture/dual-catalog/encoded"])
    );
    assert_eq!(report["imports"][0]["resolved"], "catalog/normalize.ts");
    assert_eq!(report["imports"][1]["status"], "unresolved");
    assert_eq!(
        report["imports"][2]["resolved"],
        "catalog/dist-probe/feature.ts"
    );
    insta::assert_snapshot!(
        "ordered_urls",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

#[test]
fn workspace_redirect_importers_preserve_load_kind_with_and_without_tests() {
    let fixture = gitignore_fixture::materialize_saved("../importers/reverse-redirect");
    for (file, expected) in [
        ("core/format.ts", json!(["app/index.ts"])),
        ("core/format.cts", json!(["app/index.cts"])),
        (
            "core/exact.ts",
            json!(["app/exact.ts", "app/lazy.ts", "app/side-effect.ts"]),
        ),
        ("core/common.cts", json!(["app/exact.cts"])),
        ("core/private/format.ts", json!(["app/fallback.ts"])),
        ("core/private/format.cts", json!(["app/fallback.cts"])),
        ("core/wide/format.ts", json!(["app/wide.ts"])),
        ("core/wide/format.cts", json!(["app/wide.cts"])),
        ("core/barrel.ts", json!(["app/init.ts"])),
        ("core/external.ts", json!([])),
        ("core/external.cts", json!([])),
        // CJS `require('#local')` bindings are now projected into `ts_symbols`
        // with `ImportKind::Require` preserved, so `app/local-user.cts` is tracked.
        ("app/local.cts", json!(["app/local-user.cts"])),
    ] {
        for tests in [false, true] {
            let mut command = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"));
            command
                .current_dir(fixture.path())
                .args(["importers", file, "--root", ".", "--json"]);
            if tests {
                command.arg("--tests");
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let report: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(report["directImporters"], expected, "{file}, tests={tests}");
            assert_eq!(
                report["dependentsCount"],
                expected.as_array().unwrap().len()
            );
        }
    }
}

#[test]
fn redirected_side_effect_load_does_not_consume_star_exports() {
    let fixture = gitignore_fixture::materialize_saved("../importers/reverse-redirect");
    let output = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(fixture.path())
        .args(["exports-of", "core/barrel.ts", "--root", ".", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["exports"][0]["name"], "*");
    assert_eq!(report["exports"][0]["importers"], json!([]));
}

#[test]
fn created_require_redirects_use_loader_scope_and_preserve_ordinary_queries() {
    let fixture = gitignore_fixture::materialize_saved("../importers/created-redirect");
    let root = fixture.path();
    let query = |file: &str, tests: bool| {
        let mut command = super::super::fixture_command(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .current_dir(root)
            .args(["importers", file, "--root", ".", "--json"]);
        if tests {
            command.arg("--tests");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut reports = serde_json::Map::new();
    for (file, expected) in [
        (
            "core/common.cts",
            json!([
                "app/ambiguous.mts",
                "app/filename-meta.mts",
                "app/filename-url-base.mts",
                "app/filename.cts",
                "app/here.mts",
                "app/unknown.mts"
            ]),
        ),
        (
            "core/alternate.cts",
            json!([
                "app/ambiguous.mts",
                "app/away.mts",
                "app/filename-url-base.mts",
                "app/unknown.mts"
            ]),
        ),
        ("core/node-common.cts", json!(["app/node-here.mts"])),
        ("core/node-alternate.cts", json!(["app/node-away.mts"])),
        ("core/node-default.cts", json!(["app/node-direct.cts"])),
        ("core/node-esm.cts", json!([])),
        (
            "core/conditional-common.cts",
            json!(["app/node-away.mts", "app/node-here.mts"]),
        ),
        (
            "core/conditional-default.cts",
            json!(["app/node-direct.cts"]),
        ),
        ("core/conditional-esm.cts", json!([])),
        ("core/format.cts", json!(["app/wild.mts"])),
        ("core/esm.cts", json!([])),
        ("core/ts-target.cts", json!(["app/node-ts-alias.mts"])),
        ("app/ts-stub.mts", json!(["app/static-ts-alias.mts"])),
        ("legacy/main.cts", json!(["app/node-legacy.mts"])),
        ("legacy/module.mts", json!([])),
        (
            "legacy-shadow/entry.js",
            json!(["app/node-legacy-shadow.mts"]),
        ),
        ("legacy-shadow/entry.ts", json!([])),
        ("legacy/settings.json", json!([])),
        (
            "legacy/explicit.json",
            json!(["app/node-legacy-explicit.mts"]),
        ),
        ("core/import-only.mts", json!([])),
        ("app/local.cts", json!(["app/plain.ts"])),
    ] {
        let plain = query(file, false);
        let mut with_tests = query(file, true);
        assert_eq!(plain["directImporters"], expected, "{file}");
        assert!(with_tests
            .as_object_mut()
            .unwrap()
            .remove("testImpact")
            .is_some());
        assert_eq!(plain, with_tests, "{file}");
        reports.insert(file.to_owned(), plain);
    }
    std::fs::copy(
        root.join("app/plain-manifest.txt"),
        root.join("app/package.json"),
    )
    .unwrap();
    assert_eq!(query("app/local.cts", false), reports["app/local.cts"]);
    insta::assert_snapshot!(
        "created_redirects",
        serde_json::to_string_pretty(&reports).unwrap()
    );
}
