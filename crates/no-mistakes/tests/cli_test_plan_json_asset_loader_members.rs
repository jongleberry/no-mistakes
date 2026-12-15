// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{assert_fallback, plan, selected};
use crate::gitignore_fixture;
use serde_json::json;

const DYNAMIC_FIXTURE: &str = "../test-plan/json-asset-bindings/dynamic-loaders";

#[test]
fn json_asset_computed_loader_and_member_precision_cases() {
    let cases: &[(&str, Option<&str>)] = &[
        (
            "cases/module-computed-const-reader.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/module-computed-const-dynamic-arg.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/module-computed-const-unrelated.txt", None),
        ("cases/module-computed-const-nonloader.txt", None),
        (
            "cases/module-computed-unknown-key.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/module-computed-mutable-key.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/module-computed-alias-escape.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/require-resolve-direct.txt", None),
        ("cases/require-resolve-computed.txt", None),
        ("cases/create-require-resolve-direct.txt", None),
        ("cases/create-require-resolve-inline.txt", None),
        (
            "cases/require-resolve-value-escape.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-resolve-value-escape.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/require-resolve-builtin.txt", None),
        ("cases/require-resolve-dual.txt", None),
        (
            "cases/require-resolve-unknown.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/require-main-boolean.txt", None),
        ("cases/require-main-dot.txt", None),
        ("cases/require-main-computed.txt", None),
        ("cases/require-alias-main.txt", None),
        (
            "cases/require-alias-reader.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-main-require-call.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-callable-member-call.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-cache-member.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/create-require-main-dot.txt", None),
        (
            "cases/create-require-resolve-computed-json-read.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-resolve-json-read.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-resolve-dynamic-arg.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/require-main-passed-to-helper.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/require-main-filename.txt", None),
    ];

    for &(case, fallback) in cases {
        let fixture = gitignore_fixture::materialize_saved(DYNAMIC_FIXTURE);
        let root = fixture.path();
        if case == "cases/require-resolve-dual.txt" {
            std::fs::copy(root.join("cases/workspaces.txt"), root.join("package.json")).unwrap();
        }
        std::fs::copy(
            no_mistakes_invocation::RepoPath::resolve_native_path(root, std::path::Path::new(case)),
            no_mistakes_invocation::RepoPath::resolve_native_path(
                root,
                std::path::Path::new("reader.test.ts"),
            ),
        )
        .unwrap();
        let enabled = plan(root, Some("vitest"), &["--diff", "phrases.diff"]);
        let disabled = plan(
            root,
            Some("vitest"),
            &[
                "--config",
                "disabled.no-mistakes.yml",
                "--diff",
                "phrases.diff",
            ],
        );
        assert_eq!(
            selected(&disabled),
            json!(["display.test.ts", "reader.test.ts"]),
            "{case}: ordinary plan must select both tests: {disabled:#}"
        );
        if let Some(reason) = fallback {
            assert_eq!(
                selected(&enabled),
                selected(&disabled),
                "{case}: filtered plan must match ordinary plan: {enabled:#}"
            );
            assert_eq!(enabled["groups"], disabled["groups"], "{case}");
            assert_fallback(&enabled, "phrases.json", reason);
            if case == "cases/require-resolve-unknown.txt" {
                insta::assert_snapshot!("unresolved_path", enabled["warnings"].to_string());
            }
        } else {
            assert_eq!(
                selected(&enabled),
                json!(["display.test.ts"]),
                "{case}: non-escaping loader member must stay narrowed: {enabled:#}"
            );
            assert_eq!(enabled["warnings"], disabled["warnings"], "{case}");
            assert!(
                enabled["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|warning| warning["type"] != "json-asset-key-fallback"),
                "{case}: unexpected json-asset-key-fallback warning: {enabled:#}"
            );
        }
    }
}

#[test]
fn json_asset_disconnected_file_loader_escapes_do_not_block_narrowing() {
    let fixture = gitignore_fixture::materialize_saved(DYNAMIC_FIXTURE);
    let root = fixture.path();
    std::fs::copy(
        no_mistakes_invocation::RepoPath::resolve_native_path(
            root,
            std::path::Path::new("cases/require-main-dot.txt"),
        ),
        no_mistakes_invocation::RepoPath::resolve_native_path(
            root,
            std::path::Path::new("reader.test.ts"),
        ),
    )
    .unwrap();
    std::fs::copy(
        no_mistakes_invocation::RepoPath::resolve_native_path(
            root,
            std::path::Path::new("cases/disconnected-loader-escapes.txt"),
        ),
        no_mistakes_invocation::RepoPath::resolve_native_path(
            root,
            std::path::Path::new("unrelated.ts"),
        ),
    )
    .unwrap();
    let enabled = plan(root, Some("vitest"), &["--diff", "phrases.diff"]);
    let disabled = plan(
        root,
        Some("vitest"),
        &[
            "--config",
            "disabled.no-mistakes.yml",
            "--diff",
            "phrases.diff",
        ],
    );
    assert_eq!(
        selected(&disabled),
        json!(["display.test.ts", "reader.test.ts"]),
        "{disabled:#}"
    );
    assert_eq!(
        selected(&enabled),
        json!(["display.test.ts"]),
        "{enabled:#}"
    );
    assert_eq!(enabled["warnings"], disabled["warnings"], "{enabled:#}");
}

#[test]
fn json_asset_loader_member_cases_match_across_vitest_jest_and_playwright() {
    let cases: &[(&str, bool)] = &[
        ("cases/runner-require-main-dot.txt", false),
        ("cases/runner-require-main-computed.txt", false),
        ("cases/runner-require-alias-main.txt", false),
        ("cases/runner-require-resolve.txt", false),
        ("cases/runner-create-require-resolve.txt", false),
        ("cases/runner-require-callable-member.txt", true),
        ("cases/runner-require-main-require.txt", true),
        ("cases/runner-module-computed-const.txt", true),
        ("cases/runner-module-computed-unknown.txt", true),
        ("cases/runner-require-main-passed-to-helper.txt", true),
        ("cases/runner-create-require-resolve-json.txt", true),
    ];
    let source_root = no_mistakes_invocation::RepoPath::resolve_native_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        std::path::Path::new("../../fixtures/test-plan/json-asset-bindings/dynamic-loaders"),
    );

    for &(case, expect_fallback) in cases {
        let fixture =
            gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/loader-aliases");
        let root = fixture.path();
        std::fs::copy(
            no_mistakes_invocation::RepoPath::resolve_native_path(
                &source_root,
                std::path::Path::new(case),
            ),
            no_mistakes_invocation::RepoPath::resolve_native_path(
                root,
                std::path::Path::new("reader.js"),
            ),
        )
        .unwrap();
        for (runner, suffix) in [
            ("vitest", "test.js"),
            ("jest", "test.js"),
            ("playwright", "spec.ts"),
        ] {
            let enabled = plan(root, Some(runner), &["--diff", "phrases.diff"]);
            let disabled = plan(
                root,
                Some(runner),
                &[
                    "--config",
                    "disabled.no-mistakes.yml",
                    "--diff",
                    "phrases.diff",
                ],
            );
            assert_eq!(
                selected(&disabled),
                json!([format!("display.{suffix}"), format!("reader.{suffix}")]),
                "{case} {runner}"
            );
            if expect_fallback {
                assert_eq!(
                    enabled["selected_tests"], disabled["selected_tests"],
                    "{case} {runner}"
                );
                assert_fallback(
                    &enabled,
                    "phrases.json",
                    "untraceable catalog namespace in reader.js",
                );
            } else {
                assert_eq!(
                    selected(&enabled),
                    json!([format!("display.{suffix}")]),
                    "{case} {runner}: {enabled:#}"
                );
                assert_eq!(enabled["warnings"], disabled["warnings"], "{case} {runner}");
            }
        }
    }
}

#[test]
fn json_asset_node_condition_keeps_the_raw_catalog_reader() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
    let root = fixture.path();
    assert_node_catalog_reader(root);
    std::fs::copy(root.join("alias-manifest.txt"), root.join("package.json")).unwrap();
    std::fs::copy(root.join("alias-reader.txt"), root.join("reader.test.ts")).unwrap();
    assert_node_catalog_reader(root);
    for manifest in [
        "array-manifest.txt",
        "blocked-manifest.txt",
        "encoded-manifest.txt",
    ] {
        let fixture =
            gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/node-condition");
        let root = fixture.path();
        std::fs::copy(
            root.join("catalog").join(manifest),
            root.join("catalog/package.json"),
        )
        .unwrap();
        assert_node_catalog_reader(root);
    }
}

fn assert_node_catalog_reader(root: &std::path::Path) {
    let enabled = plan(root, Some("vitest"), &["--diff", "phrases.diff"]);
    let disabled = plan(
        root,
        Some("vitest"),
        &[
            "--config",
            "disabled.no-mistakes.yml",
            "--diff",
            "phrases.diff",
        ],
    );
    assert_eq!(
        selected(&disabled),
        json!(["display.test.ts", "reader.test.ts"])
    );
    assert_eq!(selected(&enabled), selected(&disabled), "{enabled:#}");
    assert_fallback(
        &enabled,
        "catalog/phrases.json",
        "untraceable catalog namespace in reader.test.ts",
    );
}
