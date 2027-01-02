use super::tests::parse_cfg_ty as parse_cfg;
use super::*;
use std::collections::HashSet;
use std::path::PathBuf;

#[test]
fn post_init_esm_writes_mark_sveltekit_config_unreadable() {
    for src in [
        r#"const config = { kit: { paths: { base: "/a" } } }; config.kit.paths.base = process.env.BASE; export default config;"#,
        r#"const config = { kit: { files: { routes: "src/routes" } } }; config.kit.files.routes = "custom/routes"; export default config;"#,
        r#"const config = { kit: { files: { params: "src/params" } } }; config.kit.files.params = "custom/params"; export default config;"#,
        r#"const config = { kit: { moduleExtensions: [".ts"] } }; config.kit.moduleExtensions.push(".mts"); export default config;"#,
        r#"const config = { extensions: [".svelte"], kit: {} }; config.extensions.push(".svx"); export default config;"#,
        r#"const paths = { base: "/a" }; paths.base = process.env.BASE; export default { kit: { paths } };"#,
        r#"const exts = [".svelte"]; exts.push(".svx"); export default { extensions: exts, kit: {} };"#,
    ] {
        let cfg = parse_cfg(src, false);
        assert!(cfg.warning_summary("svelte.config.js").is_some(), "{src}");
    }

    let untouched = parse_cfg(
        r#"const config = { preprocess: [], kit: { paths: { base: "/app" } } }; config.preprocess = [1]; export default config;"#,
        false,
    );
    assert_eq!(
        untouched.effective_base_path(),
        ConfigValue::Known("/app".into())
    );
    assert_eq!(untouched.warning_summary("svelte.config.js"), None);

    let plain_dyn = parse_cfg(r#"import cfg from "./base.js"; export default cfg;"#, false);
    assert!(!plain_dyn.has_kit);
    assert!(plain_dyn.unreadable_config.is_some());
}

#[test]
fn post_init_cjs_writes_mark_sveltekit_config_unreadable() {
    for src in [
        r#"module.exports = { kit: { paths: { base: "/a" } } }; module.exports.kit.paths.base = process.env.BASE;"#,
        r#"module.exports = { kit: { files: { routes: "src/routes" } } }; module.exports.kit.files.routes = "custom/routes";"#,
        r#"module.exports = { kit: { moduleExtensions: [".ts"] } }; module.exports.kit.moduleExtensions = [".mts"];"#,
        r#"module.exports = { extensions: [".svelte"], kit: {} }; module.exports.extensions.push(".svx");"#,
        r#"exports.kit = { files: { routes: "src/routes" } }; exports.kit.files.routes = "other";"#,
        r#"module.exports = { kit: {} }; Object.assign(module.exports.kit, { paths: { base: "/x" } });"#,
        r#"module.exports = { kit: { paths: { base: "/a" } } }; const p = module.exports.kit.paths; p.base = "/b";"#,
    ] {
        let cfg = parse_cfg(src, true);
        assert!(cfg.unreadable_config.is_some(), "{src}");
        assert!(cfg.warning_summary("svelte.config.cjs").is_some(), "{src}");
    }
}

#[test]
fn unreadable_params_and_extensions_widen_classification_and_layout_index() {
    let cfg = parse_cfg(
        r#"export default { extensions: getExts(), kit: { moduleExtensions: getModExts(), files: { params: process.env.PARAMS } } };"#,
        false,
    );
    assert_eq!(
        classify_route_file("+page.svx", &cfg),
        Some(SvelteRouteFileKind::PageComponent { reset: None })
    );
    assert_eq!(
        classify_route_file("+page@.svx", &cfg),
        Some(SvelteRouteFileKind::PageComponent {
            reset: Some(String::new())
        })
    );
    assert_eq!(
        classify_route_file("+page.server.mts", &cfg),
        Some(SvelteRouteFileKind::PageServer)
    );
    assert_eq!(
        classify_route_file("+server.mts", &cfg),
        Some(SvelteRouteFileKind::Endpoint)
    );
    assert_eq!(
        classify_route_file("+layout.server.mts", &cfg),
        Some(SvelteRouteFileKind::LayoutServer)
    );
    assert_eq!(
        classify_route_file("+layout.mts", &cfg),
        Some(SvelteRouteFileKind::LayoutUniversal)
    );
    assert_eq!(
        classify_route_file("+layout.svx", &cfg),
        Some(SvelteRouteFileKind::LayoutComponent { reset: None })
    );
    assert_eq!(
        classify_route_file("+page.mts", &cfg),
        Some(SvelteRouteFileKind::PageUniversal)
    );
    assert_eq!(
        classify_route_file("+error.svx", &cfg),
        Some(SvelteRouteFileKind::Error)
    );
    assert_eq!(
        classify_route_file("+layout@(app).svx", &cfg),
        Some(SvelteRouteFileKind::LayoutComponent {
            reset: Some("(app)".into())
        })
    );
    assert_eq!(classify_route_file("+foo.svx", &cfg), None);
    assert_eq!(classify_route_file("+page.", &cfg), None);
    assert_eq!(classify_route_file("+page", &cfg), None);

    let comp_only = parse_cfg(
        r#"export default { extensions: getExts(), kit: {} };"#,
        false,
    );
    assert_eq!(
        classify_route_file("+page.svx", &comp_only),
        Some(SvelteRouteFileKind::PageComponent { reset: None })
    );
    assert_eq!(
        classify_route_file("+layout.svx", &comp_only),
        Some(SvelteRouteFileKind::LayoutComponent { reset: None })
    );

    let root = PathBuf::from("/repo");
    let routes = root.join("src/routes");
    let all: HashSet<PathBuf> = [
        "src/hooks.server.mts",
        "src/hooks.client.mts",
        "src/params.mts",
        "custom/matchers/int.mts",
        "README.md",
        "src/routes/+layout.svx",
        "src/routes/items/[id=int]/+page.svelte",
        "src/routes/items/[id=int]/+page.server.mts",
        "src/routes/api/+server.mts",
    ]
    .into_iter()
    .map(|p| root.join(p))
    .collect();

    let index = SvelteKitLayoutIndex::build(&routes, &root, &cfg, &all);
    let item = index.collect_for_route(
        &root.join("src/routes/items/[id=int]/+page.server.mts"),
        &cfg,
        &all,
    );
    assert!(
        item.contains(&root.join("src/routes/+layout.svx")),
        "{item:?}"
    );
    assert!(item.contains(&root.join("src/params.mts")), "{item:?}");
    assert!(
        item.contains(&root.join("custom/matchers/int.mts")),
        "{item:?}"
    );
    assert!(!item.contains(&root.join("README.md")), "{item:?}");

    let api = index.collect_for_route(&root.join("src/routes/api/+server.mts"), &cfg, &all);
    assert!(
        !api.contains(&root.join("src/routes/+layout.svx")),
        "{api:?}"
    );

    let root_files = collect_root_hooks_and_params(&root, &cfg, &all);
    assert!(
        root_files.contains(&root.join("src/params.mts")),
        "{root_files:?}"
    );
    assert!(
        root_files.contains(&root.join("custom/matchers/int.mts")),
        "{root_files:?}"
    );
    assert!(
        !root_files.contains(&root.join("README.md")),
        "{root_files:?}"
    );
}
