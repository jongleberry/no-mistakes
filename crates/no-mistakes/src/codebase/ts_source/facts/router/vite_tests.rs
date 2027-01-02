use super::remix;
use crate::codebase::ts_source::facts::router::{Config, Directory};
use std::path::Path;

fn parse_vite(source: &str) -> Option<Config> {
    crate::ast::with_program(Path::new("vite.config.ts"), source, |program, _| {
        let mut config = Config::default();
        remix(program, None, &mut config).map(|()| config)
    })
    .unwrap()
}

#[test]
fn cjs_require_and_mutations_reach_remix_plugin() {
    let direct = parse_vite(
        r#"
        const { vitePlugin: remix } = require("@remix-run/dev");
        module.exports = { plugins: [remix({ appDirectory: "web" })] };
        "#,
    )
    .expect("cjs direct call");
    assert!(direct.remix_plugin);
    assert_eq!(direct.directory, Directory::Known("web".into()));

    let ns_direct = parse_vite(
        r#"
        const remixDev = require("@remix-run/dev");
        module.exports = { plugins: [remixDev.vitePlugin({ appDirectory: "web" })] };
        "#,
    )
    .expect("cjs namespace call");
    assert!(ns_direct.remix_plugin);
    assert_eq!(ns_direct.directory, Directory::Known("web".into()));

    let shadowed_require = parse_vite(
        r#"
        const require = () => ({ vitePlugin: () => ({}) });
        const { vitePlugin: remix } = require("@remix-run/dev");
        module.exports = { plugins: [remix({ appDirectory: "web" })] };
        "#,
    );
    assert!(shadowed_require.is_none());

    let pushed = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        import { defineConfig } from "vite";
        const plugins = [];
        plugins.push(remix({ appDirectory: "web" }));
        export default defineConfig({ plugins });
        "#,
    )
    .expect("pushed plugins");
    assert!(pushed.remix_plugin);
    assert_eq!(pushed.directory, Directory::Unknown);
    assert!(pushed.incomplete);

    let assigned = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const cfg = { plugins: [] };
        Object.assign(cfg, { plugins: [remix({ appDirectory: "web" })] });
        export default cfg;
        "#,
    )
    .expect("Object.assign config");
    assert!(assigned.remix_plugin);
    assert_eq!(assigned.directory, Directory::Unknown);
    assert!(assigned.incomplete);
}

#[test]
fn spreads_multiple_calls_and_namespace_define_config() {
    let spread_before = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        import * as vite from "vite";
        const base = {};
        export default vite.defineConfig({ ...base, plugins: [remix({ appDirectory: "web" })] });
        "#,
    )
    .expect("spread before plugins");
    assert_eq!(spread_before.directory, Directory::Known("web".into()));

    let spread_after = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const base = {};
        export default { plugins: [remix({ appDirectory: "web" })], ...base };
        "#,
    )
    .expect("spread after plugins");
    assert_eq!(spread_after.directory, Directory::Unknown);
    assert!(spread_after.incomplete);

    let multi = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        export default { plugins: [remix({ appDirectory: "a" }), remix({ appDirectory: "b" })] };
        "#,
    )
    .expect("multiple remix calls");
    assert_eq!(multi.directory, Directory::Unknown);
    assert!(multi.incomplete);

    let spread_plugin = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const extra = [remix({ appDirectory: "web" })];
        export default { plugins: [...extra] };
        "#,
    )
    .expect("spread in plugins");
    assert_eq!(spread_plugin.directory, Directory::Unknown);
    assert!(spread_plugin.incomplete);

    let no_plugins = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const unused = remix({ appDirectory: "web" });
        export default { server: { port: 3000 } };
        "#,
    );
    assert!(no_plugins.is_none());

    let destructured_ns = parse_vite(
        r#"
        import * as remixDev from "@remix-run/dev";
        const { vitePlugin } = remixDev;
        export default () => ({ plugins: [vitePlugin({ appDirectory: "web" })] });
        "#,
    )
    .expect("destructured namespace");
    assert_eq!(destructured_ns.directory, Directory::Unknown);
    assert!(destructured_ns.incomplete);

    let spread_arg = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const args = [{ appDirectory: "web" }] as const;
        export default defineConfig({ plugins: [remix(...args)] });
        "#,
    )
    .expect("spread arg to remix");
    assert_eq!(spread_arg.directory, Directory::Unknown);
    assert!(spread_arg.incomplete);

    let fn_helper = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        function makePlugin() { return remix({ appDirectory: "web" }); }
        export default { plugins: [makePlugin()] };
        "#,
    )
    .expect("function declaration wrapper");
    assert_eq!(fn_helper.directory, Directory::Unknown);
    assert!(fn_helper.incomplete);

    let computed_mutation = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const cfg: Record<string, unknown> = {};
        cfg["plugins"] = [remix({ appDirectory: "web" })];
        export default cfg;
        "#,
    )
    .expect("computed property mutation");
    assert_eq!(computed_mutation.directory, Directory::Unknown);
    assert!(computed_mutation.incomplete);

    let computed_method = parse_vite(
        r#"
        import { vitePlugin as remix } from "@remix-run/dev";
        const plugins: unknown[] = [];
        plugins["push"](remix({ appDirectory: "web" }));
        export default { plugins };
        "#,
    )
    .expect("computed method call mutation");
    assert_eq!(computed_method.directory, Directory::Unknown);
    assert!(computed_method.incomplete);
}
