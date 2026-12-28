// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{assert_fallback, gitignore_fixture, json, plan, selected};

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
                json!(["forwarded.test.ts", "imported.test.ts", "star.test.ts"]),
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

#[test]
fn json_asset_loader_expands_the_project_import_closure() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/injected-scope");
    for config in [".no-mistakes.yml", "disabled.no-mistakes.yml"] {
        let report = plan(
            fixture.path(),
            Some("vitest"),
            &["--config", config, "--diff", "phrases.diff"],
        );
        assert_eq!(report["inventory"]["scope"], "projects");
        assert_eq!(
            selected(&report),
            json!(["app/banner.test.ts"]),
            "{report:#}"
        );
        if config == ".no-mistakes.yml" {
            assert_fallback(&report, "phrases.json", "untraceable catalog namespace");
        }
    }
}

#[test]
fn json_asset_commonjs_callbacks_keep_the_imported_directory() {
    let fixture =
        gitignore_fixture::materialize_saved("../test-plan/json-asset-bindings/injected-origin");
    for runner in [Some("vitest"), None] {
        for config in [".no-mistakes.yml", "disabled.no-mistakes.yml"] {
            let changed = |file| {
                plan(
                    fixture.path(),
                    runner,
                    &[
                        "--config",
                        config,
                        "--changed-file",
                        file,
                        "--full-suite-threshold",
                        "off",
                    ],
                )
            };
            let report = changed("reader/banner.cjs");
            assert_eq!(
                selected(&report),
                json!([
                    "cjs-alias-chain.test.ts",
                    "cjs-alias-computed.test.ts",
                    "cjs-alias-const.test.ts",
                    "cjs-alias-detour.test.ts",
                    "cjs-alias-preserve.test.ts",
                    "cjs-alias-restore.test.ts",
                    "cjs-alias-reverse.test.ts",
                    "cjs-alias-saved.test.ts",
                    "cjs-alias-self.test.ts",
                    "cjs-alias-target.test.ts",
                    "cjs-bridge.test.ts",
                    "cjs-direct.test.ts",
                    "cjs-named.test.ts",
                    "cjs-namespace.test.ts",
                    "cjs-relay-alias.test.ts",
                    "cjs-relay-all.test.ts",
                    "cjs-relay-chain.test.ts",
                    "cjs-relay-member.test.ts",
                    "cjs-relay-named.test.ts",
                    "cjs-replace-discard.test.ts",
                    "cjs-replace-pick.test.ts"
                ]),
                "{report:#}"
            );
            let local = changed("replace/banner.cjs");
            assert_eq!(
                selected(&local),
                json!([
                    "cjs-replace-detached.test.ts",
                    "cjs-replace-group-alias.test.ts",
                    "cjs-replace-group.test.ts",
                    "cjs-replace-named.test.ts",
                    "cjs-replace-override.test.ts",
                    "cjs-replace-property.test.ts",
                    "cjs-replace-reset.test.ts",
                    "cjs-replace-whole.test.ts"
                ]),
                "{local:#}"
            );
            let relay = changed("relay/banner.cjs");
            assert_eq!(selected(&relay), json!([]), "{relay:#}");
            let decoy = changed("banner.cjs");
            assert_eq!(selected(&decoy), json!([]), "{decoy:#}");
        }
    }
}
