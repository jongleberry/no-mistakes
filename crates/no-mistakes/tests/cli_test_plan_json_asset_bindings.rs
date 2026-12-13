// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{assert_fallback, plan, selected};
use crate::gitignore_fixture;
use serde_json::json;

#[test]
fn json_asset_policy_only_narrows_whole_file_selection() {
    for (case, expected, fallback) in [
        ("shadowing", json!(["display.test.ts"]), None),
        (
            "fallback",
            json!(["opaque.test.ts"]),
            Some("untraceable catalog access in opaque.test.ts"),
        ),
        (
            "scoped",
            json!(["display.test.ts", "scoped.test.ts"]),
            Some("untraceable reference to accessor \"caption\" in scoped.test.ts"),
        ),
    ] {
        let fixture = gitignore_fixture::materialize_saved(&format!(
            "../test-plan/json-asset-bindings/{case}"
        ));
        let root = fixture.path();
        for framework in [Some("vitest"), None] {
            let enabled = plan(root, framework, &["--diff", "phrases.diff"]);
            let disabled = plan(
                root,
                framework,
                &[
                    "--config",
                    "disabled.no-mistakes.yml",
                    "--diff",
                    "phrases.diff",
                ],
            );
            let with_policy = selected(&enabled);
            let whole_file = selected(&disabled);
            assert!(
                with_policy
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|test| whole_file.as_array().unwrap().contains(test)),
                "{case}: enabled {with_policy}, disabled {whole_file}"
            );
            assert_eq!(with_policy, expected, "{case}: {enabled:#}");
            if let Some(reason) = fallback {
                assert_fallback(&enabled, "phrases.json", reason);
                assert_eq!(
                    enabled["selected_tests"], disabled["selected_tests"],
                    "{case}"
                );
                assert_eq!(enabled["groups"], disabled["groups"], "{case}");
            } else {
                assert_eq!(enabled["warnings"], json!([]), "{case}");
                assert!(
                    with_policy.as_array().unwrap().len() < whole_file.as_array().unwrap().len(),
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn json_asset_accessor_import_resolves_to_its_own_module_binding() {
    let fixture = gitignore_fixture::materialize_saved(super::FIXTURE);
    let root = fixture.path();
    for (source, target) in [
        ("foreign-label.txt", "src/foreign.ts"),
        ("foreign-forest.txt", "src/forest.ts"),
        ("namespace-harbor.txt", "src/harbor.ts"),
        ("local-label.txt", "src/labels.ts"),
    ] {
        std::fs::copy(root.join(source), root.join(target)).unwrap();
    }
    let bound = plan(root, Some("vitest"), &["--diff", "edit.diff"]);
    assert_eq!(selected(&bound), json!(["harbor.test.ts"]), "{bound:#}");
    assert_eq!(bound["warnings"], json!([]));

    std::fs::copy(root.join("unresolved-forest.txt"), root.join("src/forest.ts")).unwrap();
    let unresolved = plan(root, Some("vitest"), &["--diff", "edit.diff"]);
    assert_eq!(selected(&unresolved), json!(["forest.test.ts", "harbor.test.ts"]));
    assert_fallback(
        &unresolved,
        "labels/en.json",
        "untraceable reference to accessor \"label\" in src/forest.ts",
    );
}

#[test]
fn json_asset_calls_keep_default_imports_and_fall_back_for_escaped_translators() {
    for (catalog, reader, extra_files, fallback) in [
        ("default-catalog.txt", "default-reader.txt", &[][..], None),
        ("default-clause-catalog.txt", "default-reader.txt", &[][..], None),
        (
            "captions.ts",
            "namespace-reader.txt",
            &[][..],
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "anonymous-catalog.txt",
            "default-reader.txt",
            &[][..],
            Some("untraceable catalog access in captions.ts"),
        ),
        (
            "raw-catalog.txt",
            "raw-reader.txt",
            &[][..],
            Some("untraceable catalog access in captions.ts"),
        ),
        (
            "default-clause-catalog.txt",
            "lazy-reader.txt",
            &[][..],
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "default-clause-catalog.txt",
            "renamed-reader.txt",
            &[("renamed-barrel.txt", "barrel.ts")][..],
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "default-clause-catalog.txt",
            "renamed-reader.txt",
            &[("star-barrel.txt", "barrel.ts"), ("renamed-barrel.txt", "renamed.ts")][..],
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "factory-catalog.txt",
            "factory-reader.txt",
            &[("factory-display.txt", "display.test.ts"), ("factory-export.txt", "scoped.ts")][..],
            Some("untraceable reference to accessor \"forKiln\" in reader.test.ts"),
        ),
        (
            "factory-catalog.txt",
            "factory-default-reader.txt",
            &[
                ("factory-display.txt", "display.test.ts"),
                ("factory-default-export.txt", "scoped.ts"),
            ][..],
            Some(r#"untraceable reference to accessor "forKiln" in reader.test.ts"#),
        ),
        (
            "factory-catalog.txt",
            "local-callback-reader.txt",
            &[("factory-display.txt", "display.test.ts")][..],
            Some(r#"untraceable reference to accessor "caption" in reader.test.ts"#),
        ),
        (
            "factory-catalog.txt",
            "imported-callback-reader.txt",
            &[
                ("factory-display.txt", "display.test.ts"),
                ("factory-export.txt", "scoped.ts"),
            ][..],
            Some(r#"untraceable reference to accessor "caption" in reader.test.ts"#),
        ),
        (
            "function-expression-catalog.txt",
            "function-expression-reader.txt",
            &[("function-expression-config.txt", ".no-mistakes.yml")][..],
            None,
        ),
        (
            "default-clause-catalog.txt",
            "star-import-reader.txt",
            &[
                ("star-barrel.txt", "barrel.ts"),
                ("renamed-barrel.txt", "renamed.ts"),
            ][..],
            None,
        ),
        (
            "default-clause-catalog.txt",
            "star-import-reader.txt",
            &[
                ("ambiguous-barrel.txt", "barrel.ts"),
                ("renamed-barrel.txt", "renamed.ts"),
                ("alternate-reader.txt", "alternate.ts"),
            ][..],
            Some(r#"untraceable reference to accessor "caption" in reader.test.ts"#),
        ),
        (
            "default-clause-catalog.txt",
            "star-import-reader.txt",
            &[
                ("cycle-barrel.txt", "barrel.ts"),
                ("cycle-relay.txt", "cycle.ts"),
                ("renamed-barrel.txt", "renamed.ts"),
            ][..],
            None,
        ),
        (
            "default-clause-catalog.txt",
            "nested-namespace-reader.txt",
            &[
                ("namespace-relay.txt", "barrel.ts"),
                ("renamed-barrel.txt", "renamed.ts"),
            ][..],
            Some("untraceable catalog namespace in reader.test.ts"),
        ),
        (
            "captions.ts",
            "namespace-named-reader.txt",
            &[
                ("namespace-named-barrel.txt", "barrel.ts"),
                ("alternate-caption.txt", "alternate.ts"),
            ][..],
            Some(r#"untraceable reference to accessor "caption" in reader.test.ts"#),
        ),
        (
            "captions.ts",
            "unresolved-namespace-reader.txt",
            &[
                ("unresolved-facade.txt", "facade.ts"),
                ("unresolved-namespace-barrel.txt", "barrel.ts"),
            ][..],
            Some(r#"untraceable reference to accessor "caption" in reader.test.ts"#),
        ),
    ] {
        let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/review");
        let root = fixture.path();
        std::fs::copy(root.join(reader), root.join("reader.test.ts")).unwrap();
        for (source, target) in [(catalog, "captions.ts")].into_iter().chain(extra_files.iter().copied()) {
            if source != target {
                std::fs::copy(root.join(source), root.join(target)).unwrap();
            }
        }
        let enabled = plan(root, Some("vitest"), &["--diff", "phrases.diff"]);
        assert_eq!(selected(&enabled), json!(["display.test.ts", "reader.test.ts"]), "{reader}: {enabled:#}");
        if let Some(reason) = fallback {
            assert_fallback(&enabled, "phrases.json", reason);
            let disabled = plan(root, Some("vitest"), &[
                "--config", "disabled.no-mistakes.yml", "--diff", "phrases.diff",
            ]);
            assert_eq!(enabled["selected_tests"], disabled["selected_tests"]);
        } else {
            assert_eq!(enabled["warnings"], json!([]), "{reader}");
            assert_eq!(enabled["selected_tests"][1]["reasons"][0]["via_details"][0]["type"], "json-asset-key");
        }
    }
}

#[test]
fn json_asset_bindings_only_fall_back_for_visible_or_uncertain_namespace_readers() {
    for (reader, helper, normalize, fallback) in [
        ("hidden-reader", "hidden-star", "normalize", false),
        ("shadow-reader", "hidden-star", "normalize", true),
        ("replaced-string", "hidden-star", "normalize", true),
        ("template-loader", "hidden-star", "normalize", true),
        ("dynamic-reader", "wide-star", "normalize", false),
        ("dynamic-reader", "split-star", "normalize", true),
        ("dynamic-reader", "external-star", "normalize", false),
        ("dynamic-reader", "repeated-binding", "normalize", false),
        ("require-reader", "hidden-star", "normalize", true),
        ("ambient-reader", "ambient-helper", "normalize", true),
        ("runtime-reader", "runtime-helper", "normalize", true),
        ("quoted-reader", "hidden-star", "normalize", true),
        ("template-reader", "hidden-star", "normalize", true),
        ("alternate-path-reader", "hidden-star", "normalize", true),
        ("alternate-quoted-reader", "hidden-star", "normalize", true),
        ("alias-import-reader", "hidden-star", "normalize", true),
        ("computed-reader", "hidden-star", "normalize", true),
        ("injected-reader", "hidden-star", "normalize", true),
        ("default-loader", "hidden-star", "normalize", true),
        ("dynamic-reader", "namespace-helper", "normalize", true),
        ("dynamic-reader", "missing-helper", "normalize", true),
        ("dynamic-reader", "cyclic-helper", "cyclic-normalize", true),
    ] {
        let fixture =
            gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/review");
        let root = fixture.path();
        if matches!(reader, "runtime-reader" | "alias-import-reader") {
            std::fs::copy(
                root.join("runtime-config.txt"),
                root.join("vitest.config.ts"),
            )
            .unwrap();
        }
        if helper == "wide-star" {
            // An unresolved loader outside this catalog's dependents cannot expose it.
            std::fs::copy(root.join("unrelated-loader.txt"), root.join("unrelated.ts")).unwrap();
            for stem in ["first", "second", "third", "fourth"] {
                std::fs::copy(
                    root.join(format!("{stem}.txt")),
                    root.join(format!("{stem}.ts")),
                )
                .unwrap();
            }
        }
        if helper == "split-star" {
            std::fs::copy(root.join("hidden-star.txt"), root.join("masked.ts")).unwrap();
            std::fs::copy(root.join("open-star.txt"), root.join("open.ts")).unwrap();
        }
        let catalog = match reader {
            "quoted-reader" | "template-reader" | "computed-reader" | "alternate-path-reader"
            | "alternate-quoted-reader" | "alias-import-reader" => "loader-catalog",
            _ => "default-clause-catalog",
        };
        for (source, target) in [
            (reader, "reader.test.ts"),
            (helper, "helpers.ts"),
            (normalize, "normalize.ts"),
            (catalog, "captions.ts"),
        ] {
            std::fs::copy(root.join(format!("{source}.txt")), root.join(target)).unwrap();
        }
        let enabled = plan(root, Some("vitest"), &["--diff", "phrases.diff"]);
        let disabled = plan(
            root,
            Some("vitest"),
            &[
                "--diff",
                "phrases.diff",
                "--config",
                "disabled.no-mistakes.yml",
            ],
        );
        assert_eq!(
            selected(&disabled),
            json!(["display.test.ts", "reader.test.ts"])
        );
        if fallback {
            if reader == "template-loader" {
                insta::assert_snapshot!("template_loader", enabled["warnings"].to_string());
            }
            if reader == "replaced-string" {
                insta::assert_snapshot!(
                    "replaced_string_loader",
                    enabled["selected_tests"].to_string()
                );
            }
            assert_eq!(
                selected(&enabled),
                selected(&disabled),
                "{reader} {helper}: {enabled:#}"
            );
            assert_fallback(
                &enabled,
                "phrases.json",
                "untraceable catalog namespace in reader.test.ts",
            );
        } else {
            assert_eq!(
                selected(&enabled),
                json!(["display.test.ts"]),
                "{reader} {helper}: {enabled:#}"
            );
            assert_eq!(enabled["warnings"], json!([]));
            if helper == "repeated-binding" {
                insta::assert_snapshot!(
                    "visible_namespace_reasons",
                    enabled["selected_tests"].to_string()
                );
            }
        }
    }
}

#[test]
fn json_asset_loader_aliases_keep_transitive_reader_tests_across_runners() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/loader-aliases");
    let root = fixture.path();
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
            "{runner}"
        );
        assert_eq!(enabled["selected_tests"], disabled["selected_tests"], "{runner}");
        assert_fallback(
            &enabled,
            "phrases.json",
            "untraceable catalog namespace in reader.js",
        );
    }
}

#[test]
fn json_asset_injected_loaders_respect_the_nearest_binding_without_other_imports() {
    for (reader, runner) in [
        ("template-loader", None),
        ("replaced-string", None),
        ("local-formatter", None),
        ("alias-loader", Some("vitest")),
        ("playwright-loader", Some("playwright")),
    ] {
        let expected = if reader == "local-formatter" {
            json!(["display.test.ts"])
        } else {
            json!(["display.test.ts", "reader.test.ts"])
        };
        let fixture =
            gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/review");
        let root = fixture.path();
        let install = |source: &str, target: &str| {
            std::fs::copy(root.join(format!("{source}.txt")), root.join(target)).unwrap();
        };
        install(reader, "reader.test.ts");
        if reader == "alias-loader" {
            install("runtime-config", "vitest.config.ts");
            install("alias-tsconfig", "tsconfig.json");
        }
        if reader == "playwright-loader" {
            install("playwright-display", "display.test.ts");
            install("playwright-config", "playwright.config.ts");
            install("playwright-policy", ".no-mistakes.yml");
            install("playwright-disabled", "disabled.no-mistakes.yml");
        }
        for config in [".no-mistakes.yml", "disabled.no-mistakes.yml"] {
            let report = plan(
                root,
                runner,
                &["--diff", "phrases.diff", "--config", config],
            );
            assert_eq!(selected(&report), expected, "{reader} {config}: {report:#}");
            if reader == "local-formatter" || config == "disabled.no-mistakes.yml" {
                assert_eq!(report["warnings"], json!([]), "{reader} {config}");
            } else {
                assert_fallback(
                    &report,
                    "phrases.json",
                    "untraceable catalog namespace in reader.test.ts",
                );
            }
        }
    }
}

#[test]
fn json_asset_loader_callbacks_resolve_paths_beside_the_caller() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/injected-origin");
    for runner in [Some("vitest"), None] {
        for config in [".no-mistakes.yml", "disabled.no-mistakes.yml"] {
            let report = plan(
                fixture.path(),
                runner,
                &["--config", config, "--diff", "phrases.diff"],
            );
            assert_eq!(
                selected(&report),
                json!(["display.test.ts", "nested.test.ts", "quoted.test.ts"]),
                "{runner:?} {config}: {report:#}"
            );
            if config == ".no-mistakes.yml" {
                assert_fallback(&report, "phrases.json", "untraceable catalog namespace");
            }
            let imported = plan(
                fixture.path(),
                runner,
                &["--config", config, "--changed-file", "reader/captions.ts"],
            );
            assert_eq!(
                selected(&imported),
                json!(["imported.test.ts"]),
                "{imported:#}"
            );
            let decoy = plan(
                fixture.path(),
                runner,
                &["--config", config, "--changed-file", "shared/captions.ts"],
            );
            assert_eq!(selected(&decoy), json!([]), "{decoy:#}");
        }
    }
}
