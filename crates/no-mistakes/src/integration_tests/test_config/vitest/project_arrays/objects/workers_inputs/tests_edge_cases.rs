use super::tests::eval_deps;
use super::{from_plugins, from_pool_options};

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
    let deps = eval_deps(ns, from_plugins);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/src/a.ts"));
    assert_eq!(deps[1].specifier.as_deref(), Some("/repo/src/b.ts"));

    let reassigned_plugin_arg = r#"
        import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
        let opts = { main: "./src/old.ts" };
        opts = { main: "./src/new.ts" };
        const cfg = [cloudflareTest(opts)];
    "#;
    let deps = eval_deps(reassigned_plugin_arg, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let reassigned_bool_config = r#"
        import { cloudflareTest } from "@cloudflare/vitest-plugin";
        let flag = false;
        flag = true;
        const cfg = [cloudflareTest({ config: flag })];
    "#;
    let deps = eval_deps(reassigned_bool_config, from_plugins);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let computed = r#"
        const cfg = { ["workers"]: { ["main"]: "./src/index.ts" } };
    "#;
    let deps = eval_deps(computed, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].specifier.as_deref(), Some("/repo/src/index.ts"));

    let reassigned_path_join = r#"
        import path from "node:path";
        let seg = "old.ts";
        seg = "new.ts";
        const cfg = { workers: { main: path.join(__dirname, seg) } };
    "#;
    let deps = eval_deps(reassigned_path_join, from_pool_options);
    assert_eq!(deps.len(), 1);
    assert!(deps[0].specifier.is_none());

    let non_workers_reassigned_pool = r#"
        let pool = { threads: {} };
        pool = { forks: {} };
        const cfg = pool;
    "#;
    assert!(eval_deps(non_workers_reassigned_pool, from_pool_options).is_empty());
}
