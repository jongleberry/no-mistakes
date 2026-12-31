use super::wrangler::{is_config_path, parse_main};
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

fn eval_deps(
    source: &str,
    run: impl FnOnce(&Expression<'_>, &Ctx<'_, '_>) -> Vec<VitestSetupDependency>,
) -> Vec<VitestSetupDependency> {
    let path = Path::new("/repo/vitest.config.ts");
    let resolver = NoopResolver;
    crate::ast::with_program(path, source, |program, source| {
        let expr = program
            .body
            .iter()
            .find_map(|stmt| match stmt {
                Statement::VariableDeclaration(decl) => {
                    decl.declarations.first().and_then(|d| d.init.as_ref())
                }
                _ => None,
            })
            .expect("fixture snippet must contain a variable initializer");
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

#[test]
fn parses_json_jsonc_and_toml_main_with_env_override() {
    let jsonc = r#"{
        // comment
        "main": "./src/index.ts",
        "env": { "staging": { "main": "./src/staging.ts", }, },
    }"#;
    assert_eq!(
        parse_main(jsonc, "jsonc", None).as_deref(),
        Some("./src/index.ts")
    );
    assert_eq!(
        parse_main(jsonc, "jsonc", Some("staging")).as_deref(),
        Some("./src/staging.ts")
    );
    assert_eq!(
        parse_main(jsonc, "jsonc", Some("prod")).as_deref(),
        Some("./src/index.ts")
    );

    let json = r#"{"main":"src/worker.js"}"#;
    assert_eq!(
        parse_main(json, "json", None).as_deref(),
        Some("src/worker.js")
    );

    let toml = r#"
main = "src/index.ts"
[env.staging]
main = "src/staging.ts"
"#;
    assert_eq!(
        parse_main(toml, "toml", None).as_deref(),
        Some("src/index.ts")
    );
    assert_eq!(
        parse_main(toml, "toml", Some("staging")).as_deref(),
        Some("src/staging.ts")
    );
    assert_eq!(
        parse_main(toml, "toml", Some("other")).as_deref(),
        Some("src/index.ts")
    );
    assert_eq!(parse_main(toml, "yaml", None), None);
    assert!(is_config_path("./wrangler.jsonc"));
    assert!(is_config_path("wrangler.TOML"));
    assert!(!is_config_path("cloudflare.config.ts"));
}

#[test]
fn pool_options_handles_static_and_dynamic_shapes() {
    assert!(eval_deps("const cfg = getPool();", from_pool_options).is_empty());
    assert!(eval_deps("const cfg = { threads: {} };", from_pool_options).is_empty());

    let dyn_workers = eval_deps("const cfg = { workers: getWorkers() };", from_pool_options);
    assert_eq!(dyn_workers.len(), 1);
    assert!(dyn_workers[0].specifier.is_none());

    let no_cfg = eval_deps(
        "const cfg = { workers: { wrangler: {} } };",
        from_pool_options,
    );
    assert!(no_cfg.is_empty());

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
}

#[test]
fn plugins_handles_cloudflare_test_and_ignores_others() {
    assert!(eval_deps("const cfg = getPlugins();", from_plugins).is_empty());
    let mixed = r#"
        import { other } from "other-pkg";
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        const cfg = [, ...extra, plain, other(), cloudflareTest(), cloudflareTest({ config: false })];
    "#;
    assert!(eval_deps(mixed, from_plugins).is_empty());

    let reassigned = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        cloudflareTest = () => ({});
        const cfg = [cloudflareTest({ main: "./src/index.ts" })];
    "#;
    assert!(eval_deps(reassigned, from_plugins).is_empty());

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
    assert_eq!(deps.len(), 6);
    assert!(deps[0].specifier.is_none());
    assert!(deps[1].specifier.is_none());
    assert_eq!(deps[2].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
    assert_eq!(
        deps[3].specifier.as_deref(),
        Some("/repo/cloudflare.config.ts")
    );
    assert_eq!(deps[4].specifier.as_deref(), Some("/repo/src/override.ts"));
    assert_eq!(deps[5].specifier.as_deref(), Some("/repo/wrangler.jsonc"));
}
