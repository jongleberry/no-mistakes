use super::wrangler::{is_config_path, parse_mains, ParsedMains, WranglerEnv};
use super::{from_plugins, from_pool_options};
use crate::codebase::ts_resolver::{ImportClassification, ImportResolution};
use crate::integration_tests::test_config::vitest::project_arrays::{
    import_bindings, shared, top_level_function_bodies, Ctx,
};
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{Expression, Statement};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

struct NoopResolver;

impl ImportResolution for NoopResolver {
    fn matches_paths_alias(&self, _: &str, _: &Path) -> bool {
        false
    }
    fn resolve(&self, _: &str, _: &Path) -> Option<PathBuf> {
        None
    }
    fn resolution_candidates(&self, _: &str, _: &Path) -> BTreeSet<PathBuf> {
        BTreeSet::new()
    }
    fn visible_files(&self) -> Option<&dyn crate::codebase::ts_resolver::VisiblePathLookup> {
        None
    }
    fn classify_import(
        &self,
        _: &str,
        _: &Path,
        _: &crate::codebase::workspaces::IndexedWorkspaceMap,
        _: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
        _: crate::codebase::dependencies::extract::ImportKind,
    ) -> ImportClassification {
        unreachable!("workers_inputs tests do not classify imports")
    }
}

pub(super) fn eval_deps(
    source: &str,
    run: impl for<'a> FnOnce(&'a Expression<'a>, &Ctx<'a, '_>) -> Vec<VitestSetupDependency>,
) -> Vec<VitestSetupDependency> {
    let path = Path::new("/repo/vitest.config.ts");
    let resolver = NoopResolver;
    crate::ast::with_program(path, source, |program, source| {
        let expr = program
            .body
            .iter()
            .find_map(|stmt| match stmt {
                Statement::VariableDeclaration(decl) => decl.declarations.iter().find_map(|d| {
                    matches!(
                        &d.id,
                        oxc_ast::ast::BindingPattern::BindingIdentifier(id) if id.name == "cfg"
                    )
                    .then_some(d.init.as_ref())
                    .flatten()
                }),
                _ => None,
            })
            .expect("fixture snippet must contain a cfg initializer");
        let mut seen = BTreeSet::new();
        let mut local_seen = BTreeSet::new();
        let mut object_seen = BTreeSet::new();
        let ctx = Ctx {
            project_base: None,
            test_scope: Default::default(),
            source,
            bindings: shared::top_level_object_bindings(program),
            module: None,
            functions: top_level_function_bodies(program),
            imports: import_bindings(program),
            resolver: &resolver,
            path,
            seen: &mut seen,
            local_seen: &mut local_seen,
            object_seen: &mut object_seen,
            reassigned: shared::reassigned_program_names(program),
        };
        run(expr, &ctx)
    })
    .expect("program should parse")
}

fn with_expr<T>(source: &str, run: impl FnOnce(&Expression<'_>) -> T) -> T {
    crate::ast::with_program(Path::new("/repo/vitest.config.ts"), source, |program, _| {
        let expr = program
            .body
            .iter()
            .find_map(|stmt| match stmt {
                Statement::VariableDeclaration(decl) => {
                    decl.declarations.first().and_then(|d| d.init.as_ref())
                }
                _ => None,
            })
            .expect("expression");
        run(expr)
    })
    .expect("program should parse")
}

#[test]
fn parses_json_jsonc_and_toml_mains_for_all_env_modes() {
    let jsonc = r#"{
        // comment
        "main": "./src/index.ts",
        "env": {
            "staging": { "main": "./src/staging.ts", },
            "preview": { "main": "./src/preview.ts" },
        },
    }"#;
    assert_eq!(
        parse_mains(jsonc, "jsonc", &WranglerEnv::Default),
        ParsedMains::Ok(vec!["./src/index.ts".into()])
    );
    assert_eq!(
        parse_mains(jsonc, "jsonc", &WranglerEnv::Static("staging".into())),
        ParsedMains::Ok(vec!["./src/staging.ts".into()])
    );
    assert_eq!(
        parse_mains(jsonc, "jsonc", &WranglerEnv::Static("prod".into())),
        ParsedMains::Ok(vec!["./src/index.ts".into()])
    );
    with_expr("const e = process.env.CF_ENV;", |expr| {
        assert_eq!(
            parse_mains(jsonc, "jsonc", &WranglerEnv::Dynamic(expr)),
            ParsedMains::Ok(vec![
                "./src/index.ts".into(),
                "./src/preview.ts".into(),
                "./src/staging.ts".into(),
            ])
        );
    });

    let json = r#"{"main":"src/worker.js"}"#;
    assert_eq!(
        parse_mains(json, "json", &WranglerEnv::Default),
        ParsedMains::Ok(vec!["src/worker.js".into()])
    );
    assert_eq!(
        parse_mains(r#"{"name":"no-main"}"#, "json", &WranglerEnv::Default),
        ParsedMains::Ok(vec![])
    );
    assert_eq!(
        parse_mains(r#"{"main": 42}"#, "json", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert_eq!(
        parse_mains("{", "jsonc", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert_eq!(
        parse_mains("", "jsonc", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert_eq!(
        parse_mains("[]", "json", &WranglerEnv::Default),
        ParsedMains::Invalid
    );

    let toml = r#"
main = "src/index.ts"
[env.staging]
main = "src/staging.ts"
[env.preview]
main = "src/preview.ts"
[env.dup]
main = "src/staging.ts"
"#;
    assert_eq!(
        parse_mains(toml, "toml", &WranglerEnv::Default),
        ParsedMains::Ok(vec!["src/index.ts".into()])
    );
    assert_eq!(
        parse_mains(toml, "toml", &WranglerEnv::Static("staging".into())),
        ParsedMains::Ok(vec!["src/staging.ts".into()])
    );
    assert_eq!(
        parse_mains(toml, "toml", &WranglerEnv::Static("other".into())),
        ParsedMains::Ok(vec!["src/index.ts".into()])
    );
    with_expr("const e = process.env.CF_ENV;", |expr| {
        assert_eq!(
            parse_mains(toml, "toml", &WranglerEnv::Dynamic(expr)),
            ParsedMains::Ok(vec![
                "src/index.ts".into(),
                "src/preview.ts".into(),
                "src/staging.ts".into(),
            ])
        );
    });
    assert_eq!(
        parse_mains("main = 123", "toml", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert_eq!(
        parse_mains("main = [", "toml", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert_eq!(
        parse_mains(toml, "yaml", &WranglerEnv::Default),
        ParsedMains::Invalid
    );
    assert!(is_config_path("./wrangler.jsonc"));
    assert!(is_config_path("wrangler.TOML"));
    assert!(!is_config_path("cloudflare.config.ts"));
}

#[test]
fn pool_options_handles_static_and_dynamic_shapes() {
    assert!(eval_deps("const cfg = getPool();", from_pool_options).is_empty());
    assert!(eval_deps("const cfg = { threads: {} };", from_pool_options).is_empty());
    assert!(eval_deps("const cfg = { workers: null };", from_pool_options).is_empty());
    assert!(eval_deps("const cfg = { workers: undefined };", from_pool_options).is_empty());

    let dyn_pool = eval_deps(
        r#"
        import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";
        const cfg = getPool();
        "#,
        from_pool_options,
    );
    assert_eq!(dyn_pool.len(), 1);
    assert!(dyn_pool[0].specifier.is_none());

    let dyn_workers = eval_deps("const cfg = { workers: getWorkers() };", from_pool_options);
    assert_eq!(dyn_workers.len(), 1);
    assert!(dyn_workers[0].specifier.is_none());

    let no_cfg = eval_deps(
        "const cfg = { workers: { wrangler: {} } };",
        from_pool_options,
    );
    assert!(no_cfg.is_empty());

    let nullish_fields = eval_deps(
        r#"
        const cfg = {
            workers: {
                main: null,
                wrangler: { configPath: "./wrangler.jsonc", environment: undefined },
            },
        };
        "#,
        from_pool_options,
    );
    assert_eq!(nullish_fields.len(), 2);
    assert_eq!(
        nullish_fields[0].specifier.as_deref(),
        Some("/repo/wrangler.jsonc")
    );
    assert_eq!(
        nullish_fields[0].field,
        crate::integration_tests::types::VitestSetupField::PoolOptionsWorkers
    );
    assert!(nullish_fields[1].specifier.is_none());

    let null_config_path = eval_deps(
        "const cfg = { workers: { wrangler: { configPath: null } } };",
        from_pool_options,
    );
    assert!(null_config_path.is_empty());

    let dyn_wrangler = eval_deps(
        "const cfg = { workers: { main: './src/index.ts', wrangler: getWrangler() } };",
        from_pool_options,
    );
    assert_eq!(dyn_wrangler.len(), 2);
    assert_eq!(
        dyn_wrangler[0].specifier.as_deref(),
        Some("/repo/src/index.ts")
    );
    assert!(dyn_wrangler[1].specifier.is_none());

    let dyn_main_and_path = eval_deps(
        "const cfg = { workers: { main: getMain(), wrangler: { configPath: getPath() } } };",
        from_pool_options,
    );
    assert_eq!(dyn_main_and_path.len(), 2);
    assert!(dyn_main_and_path.iter().all(|d| d.specifier.is_none()));

    let dyn_env = eval_deps(
        "const cfg = { workers: { wrangler: { configPath: './wrangler.toml', environment: process.env.CF_ENV } } };",
        from_pool_options,
    );
    assert_eq!(dyn_env.len(), 2);
    assert_eq!(dyn_env[0].specifier.as_deref(), Some("/repo/wrangler.toml"));
    assert!(dyn_env[1].specifier.is_none());
    assert!(dyn_env[1]
        .trigger_paths
        .contains(Path::new("/repo/wrangler.toml")));
}

#[test]
fn spreads_follow_readable_bindings_and_warn_on_opaque_ones() {
    let readable = r#"
        const baseWrangler = { configPath: "./wrangler.toml", environment: "default" };
        const overrideWrangler = { environment: "staging" };
        const sharedWorkers = { wrangler: { ...baseWrangler, ...overrideWrangler } };
        const sharedPool = { workers: { ...sharedWorkers } };
        const cfg = { ...sharedPool, ...(flag ? { threads: {} } : {}) };
    "#;
    let deps = eval_deps(readable, from_pool_options);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/wrangler.toml"));
    assert!(deps[1].specifier.is_none());

    let non_workers_opaque_pool = r#"
        import { shared } from "./shared";
        const cfg = { ...shared };
    "#;
    assert!(eval_deps(non_workers_opaque_pool, from_pool_options).is_empty());

    let workers_opaque_pool = r#"
        import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";
        import { shared } from "./shared";
        const cfg = { ...shared };
    "#;
    let deps = eval_deps(workers_opaque_pool, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let opaque_after_explicit = r#"
        import { shared } from "./shared";
        const cfg = { workers: { wrangler: { configPath: "./wrangler.toml" } }, ...shared };
    "#;
    let deps = eval_deps(opaque_after_explicit, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let opaque_workers = r#"
        import { sharedWorkers } from "./shared-workers";
        const cfg = { workers: { ...sharedWorkers } };
    "#;
    let deps = eval_deps(opaque_workers, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let opaque_wrangler = r#"
        import { sharedWrangler } from "./shared-wrangler";
        const cfg = { workers: { wrangler: { ...sharedWrangler } } };
    "#;
    let deps = eval_deps(opaque_wrangler, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let opaque_env = r#"
        import { sharedWrangler } from "./shared-wrangler";
        const cfg = { workers: { wrangler: { ...sharedWrangler, configPath: "./wrangler.toml" } } };
    "#;
    let deps = eval_deps(opaque_env, from_pool_options);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/wrangler.toml"));
    assert!(deps[1].specifier.is_none());

    let computed_key = r#"
        import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";
        const cfg = { [key]: {} };
    "#;
    let deps = eval_deps(computed_key, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());
}

#[test]
fn plugins_handles_cloudflare_test_spreads_and_ignores_others() {
    assert!(eval_deps("const cfg = getPlugins();", from_plugins).is_empty());
    let non_cf_spread = r#"
        import { other } from "other-pkg";
        const cfg = [...extra, other()];
    "#;
    assert!(eval_deps(non_cf_spread, from_plugins).is_empty());

    let mixed = r#"
        import { other } from "other-pkg";
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = [, { name: "plain" }, null, false, other(), other, cloudflareTest(), cloudflareTest({ config: false })];
    "#;
    assert!(eval_deps(mixed, from_plugins).is_empty());

    let opaque_spread = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = [...extra];
    "#;
    assert_eq!(eval_deps(opaque_spread, from_plugins).len(), 1);
    assert!(eval_deps(opaque_spread, from_plugins)[0]
        .specifier
        .is_none());

    let local_factory = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = [makeWorkers()];
    "#;
    assert_eq!(eval_deps(local_factory, from_plugins).len(), 1);
    assert!(eval_deps(local_factory, from_plugins)[0]
        .specifier
        .is_none());

    let const_and_spread = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const sharedOpts = { config: "./wrangler.jsonc" };
        const workers = cloudflareTest({ ...sharedOpts });
        const nested = [[workers]];
        const cfg = [workers, ...nested];
    "#;
    let deps = eval_deps(const_and_spread, from_plugins);
    assert_eq!(deps.len(), 4);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
    assert_eq!(
        deps[0].field,
        crate::integration_tests::types::VitestSetupField::CloudflareTest
    );
    assert!(deps[1].specifier.is_none());
    assert_eq!(deps[2].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
    assert!(deps[3].specifier.is_none());

    let reassigned_workers = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        let workers = cloudflareTest({ config: "./wrangler.jsonc" });
        workers = makeOther();
        const cfg = [workers];
    "#;
    let deps = eval_deps(reassigned_workers, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let cf_dyn_array = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = getPlugins();
    "#;
    assert!(eval_deps(cf_dyn_array, from_plugins)[0].specifier.is_none());

    let reassigned = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        cloudflareTest = () => ({});
        const cfg = [cloudflareTest({ main: "./src/index.ts" })];
    "#;
    assert_eq!(eval_deps(reassigned, from_plugins).len(), 1);
    assert!(eval_deps(reassigned, from_plugins)[0].specifier.is_none());

    let opaque_plugin_config = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        import { sharedOpts } from "./shared";
        const cfg = [cloudflareTest({ ...sharedOpts })];
    "#;
    let deps = eval_deps(opaque_plugin_config, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let dyn_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        const cfg = [cloudflareTest(getOpts())];
    "#;
    let deps = eval_deps(dyn_arg, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let config_forms = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = [
            cloudflareTest({ config: true }),
            cloudflareTest({ config: getPath() }),
            cloudflareTest({ config: "./wrangler.jsonc" }),
            cloudflareTest({ config: "./cloudflare.config.ts" }),
            cloudflareTest({ main: "./src/override.ts", wrangler: { configPath: "./wrangler.jsonc" } }),
        ];
    "#;
    let deps = eval_deps(config_forms, from_plugins);
    assert_eq!(deps.len(), 7);
    assert!(deps[0].specifier.is_none());
    assert!(deps[1].specifier.is_none());
    assert_eq!(deps[2].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
    assert!(deps[3].specifier.is_none());
    assert_eq!(
        deps[4].specifier.as_deref(),
        Some("/repo/cloudflare.config.ts")
    );
    assert_eq!(deps[5].specifier.as_deref(), Some("/repo/src/override.ts"));
    assert_eq!(deps[6].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
}
