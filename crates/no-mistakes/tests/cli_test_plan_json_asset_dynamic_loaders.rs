// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{assert_fallback, plan, selected};
use crate::gitignore_fixture;
use serde_json::json;

const DYNAMIC_FIXTURE: &str = "../test-plan/json-asset-bindings/dynamic-loaders";

#[test]
fn json_asset_dynamic_import_and_loader_cases_compare_ordinary_and_filtered_plans() {
    let cases: &[(&str, Option<&str>)] = &[
        (
            "reader.test.ts",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-dynamic-ident.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-dynamic-conditional.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-static-template-only.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-static-template-wrapped.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-static-template-barrel-open.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/import-static-template-json.txt",
            Some("untraceable catalog access in reader.test.ts"),
        ),
        (
            "cases/create-require-named-static.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-named-template.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-named-computed.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-aliased-immediate.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-namespace-member.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-cjs-destructured.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-escaped-param.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/module-require-computed.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/globalthis-require-template.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/ts-import-equals-reader.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-exported.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/node-module-rest-escape.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-optional-chain.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-factory-alias.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-reexport.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/ts-import-equals-node-module.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-parenthesized-chain.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/node-module-alias.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-export-default.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/create-require-export-named.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "cases/node-module-export-all.txt",
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        ("cases/import-static-template-unrelated.txt", None),
        ("cases/import-static-template-barrel-hidden.txt", None),
        ("cases/create-require-builtin-only.txt", None),
        ("cases/create-require-cjs-builtin-only.txt", None),
        ("cases/node-module-builtin-prop.txt", None),
        ("cases/object-require-method.txt", None),
        ("cases/ts-import-equals-unrelated.txt", None),
    ];

    for &(case, fallback) in cases {
        let fixture = gitignore_fixture::materialize_saved(DYNAMIC_FIXTURE);
        let root = fixture.path();
        if case != "reader.test.ts" {
            std::fs::copy(
                no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    std::path::Path::new(case),
                ),
                no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    std::path::Path::new("reader.test.ts"),
                ),
            )
            .unwrap();
        }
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
        } else {
            assert_eq!(
                selected(&enabled),
                json!(["display.test.ts"]),
                "{case}: unrelated loader/reader must stay narrowed: {enabled:#}"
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
fn json_asset_local_module_path_alias_preserves_namespace_escapes() {
    for case in [
        "cases/module-alias-namespace-var.txt",
        "cases/module-alias-namespace-destructure.txt",
        "cases/module-alias-computed-template.txt",
    ] {
        let fixture = gitignore_fixture::materialize_saved(DYNAMIC_FIXTURE);
        let root = fixture.path();
        for (source, target) in [
            ("cases/module-alias-tsconfig.txt", "tsconfig.json"),
            (case, "reader.test.ts"),
        ] {
            std::fs::copy(
                no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    std::path::Path::new(source),
                ),
                no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    std::path::Path::new(target),
                ),
            )
            .unwrap();
        }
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
        assert_eq!(
            selected(&enabled),
            selected(&disabled),
            "{case}: local module alias must not drop reader.test.ts: {enabled:#}"
        );
        assert_fallback(
            &enabled,
            "phrases.json",
            "untraceable catalog namespace in reader.test.ts",
        );
    }
}

#[test]
fn json_asset_dynamic_loaders_keep_transitive_reader_tests_across_runners() {
    for case in [
        "cases/runner-computed-import.txt",
        "cases/runner-static-template-import.txt",
        "cases/runner-create-require.txt",
    ] {
        let fixture = gitignore_fixture::materialize_saved(
            "../test-plan/json-asset-bindings/loader-aliases",
        );
        let root = fixture.path();
        let source_root = no_mistakes_invocation::RepoPath::resolve_native_path(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
            std::path::Path::new("../../fixtures/test-plan/json-asset-bindings/dynamic-loaders"),
        );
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
            assert_eq!(
                enabled["selected_tests"], disabled["selected_tests"],
                "{case} {runner}"
            );
            assert_fallback(
                &enabled,
                "phrases.json",
                "untraceable catalog namespace in reader.js",
            );
        }
    }
}
