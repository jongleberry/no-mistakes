use super::model::{WorkersPoolInputs, WorkersWranglerEnv};
use super::tests::{eval_deps, eval_raw};
use super::{from_plugins, from_pool_options, is_workers_pool_expr};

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
        Some(WorkersWranglerEnv::Static(ref name)) if name == "prod"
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
    let deps = eval_deps(spread_arg, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let no_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        const cfg = [cloudflareTest()];
    "#;
    assert!(eval_deps(no_arg, from_plugins).is_empty());
}
