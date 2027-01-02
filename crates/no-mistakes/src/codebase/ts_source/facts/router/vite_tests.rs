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
    for src in [
        r#"const { vitePlugin: remix } = require("@remix-run/dev");
           module.exports = { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"const remixDev = require("@remix-run/dev");
           module.exports = { plugins: [remixDev.vitePlugin({ appDirectory: "web" })] };"#,
        r#"const remix = require("@remix-run/dev").vitePlugin;
           module.exports = { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"const remix = require("@remix-run/dev")["vitePlugin"];
           module.exports = { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"const { vitePlugin: remix = fallback } = require("@remix-run/dev");
           module.exports = { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"module.exports = { plugins: [require("@remix-run/dev").vitePlugin({ appDirectory: "web" })] };"#,
        r#"export const { vitePlugin: remix } = require("@remix-run/dev");
           export default { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import * as vite from "vite";
           const base = {};
           export default vite.defineConfig({ ...base, plugins: [remix({ appDirectory: "web" })] });"#,
    ] {
        let cfg = parse_vite(src).expect(src);
        assert!(cfg.remix_plugin);
        assert_eq!(cfg.directory, Directory::Known("web".into()), "{src}");
    }

    for src in [
        r#"const require = () => ({ vitePlugin: () => ({}) });
           const { vitePlugin: remix } = require("@remix-run/dev");
           module.exports = { plugins: [remix({ appDirectory: "web" })] };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const unused = remix({ appDirectory: "web" });
           export default { server: { port: 3000 } };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const unused = remix({ appDirectory: "web" });
           const config = { server: { port: 3000 } };
           export { config as default };"#,
        r#"const other = require("@remix-run/dev").installGlobals;
           module.exports = () => ({ define: { hasOther: Boolean(other) } });"#,
        r#"const { installGlobals } = require("@remix-run/dev");
           module.exports = () => ({ define: { hasOther: Boolean(installGlobals) } });"#,
        r#"const unused = require("@remix-run/dev").vitePlugin({ appDirectory: "web" });
           module.exports = { server: { port: 3000 } };"#,
    ] {
        assert!(parse_vite(src).is_none(), "{src}");
    }
}

#[test]
fn spreads_mutations_and_exported_bindings_stay_uncertain() {
    for src in [
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import { defineConfig } from "vite";
           const plugins = [];
           plugins.push(remix({ appDirectory: "web" }));
           export default defineConfig({ plugins });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import { defineConfig } from "vite";
           const plugins = [];
           function add() { plugins.push(remix({ appDirectory: "web" })); }
           add();
           export default defineConfig({ plugins });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import { defineConfig } from "vite";
           const plugins = [];
           function addTo(list: unknown[]) { list.push(remix({ appDirectory: "web" })); }
           addTo(plugins);
           export default defineConfig({ plugins });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import { defineConfig } from "vite";
           const plugins = [];
           const n = plugins.push(remix({ appDirectory: "web" }));
           export default defineConfig({ plugins });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           import { defineConfig } from "vite";
           const plugins = [];
           if (process.env.USE_REMIX) { const p = remix({ appDirectory: "web" }); plugins.push(p); }
           export default defineConfig({ plugins });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const config = { plugins: [remix({ appDirectory: "web" })] };
           export { config as default };"#,
        r#"module.exports = () => ({ plugins: [require("@remix-run/dev").vitePlugin({ appDirectory: "web" })] });"#,
        r#"const { ...rest } = require("@remix-run/dev");
           module.exports = () => ({ plugins: [rest.vitePlugin({ appDirectory: "web" })] });"#,
        r#"function getPlugin() {
             const dev = require("@remix-run/dev");
             return dev.vitePlugin({ appDirectory: "web" });
           }
           module.exports = { plugins: [getPlugin()] };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const cfg = { plugins: [] };
           Object.assign(cfg, { plugins: [remix({ appDirectory: "web" })] });
           export default cfg;"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const base = {};
           export default { plugins: [remix({ appDirectory: "web" })], ...base };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           export default { plugins: [remix({ appDirectory: "a" }), remix({ appDirectory: "b" })] };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const extra = [remix({ appDirectory: "web" })];
           export default { plugins: [...extra] };"#,
        r#"import * as remixDev from "@remix-run/dev";
           const { vitePlugin } = remixDev;
           export default () => ({ plugins: [vitePlugin({ appDirectory: "web" })] });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const args = [{ appDirectory: "web" }] as const;
           export default defineConfig({ plugins: [remix(...args)] });"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           function makePlugin() { return remix({ appDirectory: "web" }); }
           export default { plugins: [makePlugin()] };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const cfg: Record<string, unknown> = {};
           cfg["plugins"] = [remix({ appDirectory: "web" })];
           export default cfg;"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           const plugins: unknown[] = [];
           plugins["push"](remix({ appDirectory: "web" }));
           export default { plugins };"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           export const config = { plugins: [remix({ appDirectory: "web" })] };
           export default config;"#,
        r#"import { vitePlugin as remix } from "@remix-run/dev";
           export function makeRemix() { return remix({ appDirectory: "web" }); }
           export default { plugins: [makeRemix()] };"#,
    ] {
        let cfg = parse_vite(src).expect(src);
        assert!(cfg.remix_plugin, "{src}");
        assert_eq!(cfg.directory, Directory::Unknown, "{src}");
        assert!(cfg.incomplete, "{src}");
    }
}
