use super::model::WorkersPoolInputs;
use super::{from_plugins, from_pool_options, is_workers_pool_expr};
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

pub(super) fn pool_deps(source: &str) -> Vec<VitestSetupDependency> {
    eval_raw(source, from_pool_options).into_dependencies(false)
}

pub(super) fn plugin_deps(source: &str) -> Vec<VitestSetupDependency> {
    eval_raw(source, from_plugins).into_dependencies(false)
}

fn eval_raw<T>(source: &str, run: impl for<'a> FnOnce(&'a Expression<'a>, &Ctx<'a, '_>) -> T) -> T {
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

#[test]
fn namespace_computed_keys_and_reassigned_bindings_behave_safely() {
    let ns = r#"
        import * as cf from "@cloudflare/vitest-pool-workers";
        import * as other from "other-pkg";
        const cfg = [
            other.plugin(),
            cf.cloudflareTest({ main: "./src/a.ts" }),
            cf["cloudflareTest"]({ main: "./src/b.ts" }),
        ];
    "#;
    let deps = plugin_deps(ns);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/src/a.ts"));
    assert_eq!(deps[1].specifier.as_deref(), Some("/repo/src/b.ts"));

    let reassigned_plugin_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        let opts = { main: "./src/old.ts" };
        opts = { main: "./src/new.ts" };
        const cfg = [cloudflareTest(opts)];
    "#;
    let deps = plugin_deps(reassigned_plugin_arg);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let reassigned_bool_config = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        let flag = false;
        flag = true;
        const cfg = [cloudflareTest({ config: flag })];
    "#;
    let deps = plugin_deps(reassigned_bool_config);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let computed = r#"
        const cfg = { ["workers"]: { ["main"]: "./src/index.ts" } };
    "#;
    let deps = pool_deps(computed);
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/src/index.ts"));

    let reassigned_path_join = r#"
        import path from "node:path";
        let seg = "old.ts";
        seg = "new.ts";
        const cfg = { workers: { main: path.join(__dirname, seg) } };
    "#;
    let deps = pool_deps(reassigned_path_join);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let non_workers_reassigned_pool = r#"
        let pool = { threads: {} };
        pool = { forks: {} };
        const cfg = pool;
    "#;
    assert!(pool_deps(non_workers_reassigned_pool).is_empty());
}

#[test]
fn merge_over_preserves_inherited_workers_properties_and_gates_fallbacks() {
    let root_wrangler = eval_raw(
        r#"const cfg = { workers: { wrangler: { configPath: "./wrangler.jsonc" } } };"#,
        from_pool_options,
    );
    let empty_project = eval_raw(
        r#"const cfg = { workers: { miniflare: { kvNamespaces: ["KV"] } } };"#,
        from_pool_options,
    );
    let merged = WorkersPoolInputs::merge_over(Some(root_wrangler.clone()), Some(empty_project))
        .expect("merged");
    let deps = merged.into_dependencies(true);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/wrangler.jsonc"));

    let project_main = eval_raw(
        r#"const cfg = { workers: { main: "./src/project.ts" } };"#,
        from_pool_options,
    );
    let merged_main =
        WorkersPoolInputs::merge_over(Some(root_wrangler.clone()), Some(project_main))
            .expect("merged");
    let deps = merged_main.into_dependencies(true);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/src/project.ts"));
    assert_eq!(deps[1].specifier.as_deref(), Some("/repo/wrangler.jsonc"));

    let root_env = eval_raw(
        r#"const cfg = { workers: { wrangler: { configPath: "./wrangler.jsonc", environment: "staging" } } };"#,
        from_pool_options,
    );
    let project_env = eval_raw(
        r#"const cfg = { workers: { wrangler: { environment: "prod" } } };"#,
        from_pool_options,
    );
    let merged_env =
        WorkersPoolInputs::merge_over(Some(root_env), Some(project_env)).expect("merged");
    assert!(matches!(
        merged_env.wrangler_env,
        Some(super::model::WorkersWranglerEnv::Static(ref name)) if name == "prod"
    ));
    assert!(merged_env.wrangler_config.is_some());

    assert_eq!(
        eval_raw(
            r#"const cfg = "@cloudflare/vitest-pool-workers";"#,
            is_workers_pool_expr
        ),
        Some(true)
    );
    assert_eq!(
        eval_raw(r#"const cfg = "threads";"#, is_workers_pool_expr),
        Some(false)
    );
    assert_eq!(
        eval_raw(
            r#"const cfg = process.env.CI ? "forks" : "threads";"#,
            is_workers_pool_expr
        ),
        None
    );
    assert_eq!(
        eval_raw(
            r#"const cfg = require.resolve("@cloudflare/vitest-pool-workers");"#,
            is_workers_pool_expr
        ),
        Some(true)
    );

    for snippet in [
        r#"let po = {}; po = { workers: { main: "./src/new.ts" } }; const cfg = po;"#,
        r#"import { shared } from "./shared"; const cfg = { ...shared };"#,
        r#"const base = { threads: {} }; base.workers = { main: "./src/new.ts" }; const cfg = { ...base };"#,
    ] {
        let inputs = eval_raw(snippet, from_pool_options);
        assert!(
            inputs.clone().into_dependencies(false).is_empty(),
            "{snippet}"
        );
        let gated = inputs.into_dependencies(true);
        assert_eq!(gated.len(), 1, "{snippet}");
        assert!(gated[0].specifier.is_none(), "{snippet}");
    }

    let spread_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        const args = [{ wrangler: { configPath: "./wrangler.jsonc" } }];
        const cfg = [cloudflareTest(...args)];
    "#;
    let deps = plugin_deps(spread_arg);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let no_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        const cfg = [cloudflareTest()];
    "#;
    assert!(plugin_deps(no_arg).is_empty());
}
