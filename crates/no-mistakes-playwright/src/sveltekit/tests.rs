use super::config::{parse_config_from_program, ConfigValue, SvelteKitConfig};
use super::layouts::{
    collect_hook_files, collect_layout_and_hook_files, collect_root_hooks_and_params,
};
use super::routes::{
    classify_route_file, path_to_route_pattern, route_matchers, SvelteRouteFileKind,
};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn parse_cfg(source: &str) -> SvelteKitConfig {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    parse_config_from_program(&parsed.program, source)
}

#[test]
fn route_pattern_handles_sveltekit_syntax() {
    let cases = [
        ("", "/"),
        ("(app)", "/"),
        ("(app)/dashboard/leaf", "/dashboard/leaf"),
        ("users/[id]", "/users/:id"),
        ("[[lang]]/about", "/:lang?/about"),
        ("docs/[...slug]", "/docs/**"),
        ("files/[...path]/edit", "/files/**/edit"),
        ("items/[id=int]", "/items/:id"),
        ("[[lang=locale]]/info", "/:lang?/info"),
        ("[...rest=path]/end", "/**/end"),
        ("[x+2e]well-known/security.txt", "/.well-known/security.txt"),
        ("[u+002e]env", "/.env"),
        ("[x+28]a[x+29]", "/(a)"),
        ("[x+2f]slash", "/%2Fslash"),
        ("archive-[year]", "/archive-[year]"),
        ("[file].[ext]", "/[file].[ext]"),
    ];
    for (dir, expected) in cases {
        assert_eq!(path_to_route_pattern(Path::new(dir)), expected, "dir={dir}");
    }
}

#[test]
fn route_matchers_extract_names_ignoring_groups_and_escapes() {
    assert_eq!(
        route_matchers(Path::new("(app)/items/[id=int]")),
        vec!["int"]
    );
    assert_eq!(
        route_matchers(Path::new("[[lang=locale]]/[x+2e]dot/[...rest=slug]")),
        vec!["locale", "slug"]
    );
    assert!(route_matchers(Path::new("users/[id]/[x+2e]well-known")).is_empty());
}

#[test]
fn classify_route_files_matches_sveltekit_conventions() {
    let cfg = SvelteKitConfig::default();
    assert_eq!(
        classify_route_file("+page.svelte", &cfg),
        Some(SvelteRouteFileKind::PageComponent { reset: None })
    );
    assert_eq!(
        classify_route_file("+page@.svelte", &cfg),
        Some(SvelteRouteFileKind::PageComponent {
            reset: Some(String::new())
        })
    );
    assert_eq!(
        classify_route_file("+page@(app).svelte", &cfg),
        Some(SvelteRouteFileKind::PageComponent {
            reset: Some("(app)".into())
        })
    );
    assert_eq!(
        classify_route_file("+page.ts", &cfg),
        Some(SvelteRouteFileKind::PageUniversal)
    );
    assert_eq!(
        classify_route_file("+page.server.ts", &cfg),
        Some(SvelteRouteFileKind::PageServer)
    );
    assert_eq!(
        classify_route_file("+server.ts", &cfg),
        Some(SvelteRouteFileKind::Endpoint)
    );
    assert_eq!(
        classify_route_file("+layout.svelte", &cfg),
        Some(SvelteRouteFileKind::LayoutComponent { reset: None })
    );
    assert_eq!(
        classify_route_file("+layout@(app).svelte", &cfg),
        Some(SvelteRouteFileKind::LayoutComponent {
            reset: Some("(app)".into())
        })
    );
    assert_eq!(
        classify_route_file("+layout.server.js", &cfg),
        Some(SvelteRouteFileKind::LayoutServer)
    );
    assert_eq!(
        classify_route_file("+error.svelte", &cfg),
        Some(SvelteRouteFileKind::Error)
    );
    for ignored in [
        "+page.test.ts",
        "+page.spec.ts",
        "+page.stories.svelte",
        "+page.d.ts",
        "helper.ts",
        "page.svelte",
    ] {
        assert_eq!(classify_route_file(ignored, &cfg), None, "file={ignored}");
    }
}

#[test]
fn layout_and_hook_chains_honor_resets_and_matchers() {
    let cfg = SvelteKitConfig::default();
    let root = PathBuf::from("/repo");
    let routes = root.join("src/routes");
    let all: HashSet<PathBuf> = [
        "src/hooks.server.ts",
        "src/hooks.client.ts",
        "src/hooks.ts",
        "src/params/int.ts",
        "src/routes/+layout.svelte",
        "src/routes/(app)/+layout.svelte",
        "src/routes/(app)/dashboard/+layout.svelte",
        "src/routes/(app)/dashboard/leaf/+page.svelte",
        "src/routes/(app)/dashboard/leaf/+page.server.ts",
        "src/routes/(app)/dashboard/reset-group/+page@(app).svelte",
        "src/routes/(app)/dashboard/reset-group/+page.server.ts",
        "src/routes/(app)/dashboard/reset-root/+page@.svelte",
        "src/routes/items/[id=int]/+page.svelte",
        "src/routes/api/+server.ts",
    ]
    .into_iter()
    .map(|p| root.join(p))
    .collect();

    let leaf = collect_layout_and_hook_files(
        &root.join("src/routes/(app)/dashboard/leaf/+page.svelte"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(leaf.contains(&root.join("src/routes/(app)/dashboard/+layout.svelte")));
    assert!(leaf.contains(&root.join("src/routes/(app)/+layout.svelte")));
    assert!(leaf.contains(&root.join("src/routes/+layout.svelte")));
    assert!(leaf.contains(&root.join("src/hooks.client.ts")));
    assert!(!leaf.contains(&root.join("src/params/int.ts")));

    // Sibling +page.server.ts honors +page@(app).svelte reset.
    let reset_group = collect_layout_and_hook_files(
        &root.join("src/routes/(app)/dashboard/reset-group/+page.server.ts"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(!reset_group.contains(&root.join("src/routes/(app)/dashboard/+layout.svelte")));
    assert!(reset_group.contains(&root.join("src/routes/(app)/+layout.svelte")));
    assert!(reset_group.contains(&root.join("src/routes/+layout.svelte")));

    let reset_root = collect_layout_and_hook_files(
        &root.join("src/routes/(app)/dashboard/reset-root/+page@.svelte"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(!reset_root.contains(&root.join("src/routes/(app)/dashboard/+layout.svelte")));
    assert!(!reset_root.contains(&root.join("src/routes/(app)/+layout.svelte")));
    assert!(reset_root.contains(&root.join("src/routes/+layout.svelte")));
    assert!(reset_root.contains(&root.join("src/hooks.server.ts")));

    let item = collect_layout_and_hook_files(
        &root.join("src/routes/items/[id=int]/+page.svelte"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(item.contains(&root.join("src/params/int.ts")));

    let api = collect_layout_and_hook_files(
        &root.join("src/routes/api/+server.ts"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(api.contains(&root.join("src/hooks.server.ts")));
    assert!(api.contains(&root.join("src/hooks.ts")));
    assert!(!api.contains(&root.join("src/hooks.client.ts")));
    assert!(!api.contains(&root.join("src/routes/+layout.svelte")));
}

#[test]
fn parse_svelte_config_reads_literals_aliases_and_reports_unreadable() {
    let custom = parse_cfg(
        r#"
        const routes = "./src/pages/";
        const base = "/portal";
        export default {
            kit: {
                files: { routes, hooks: { server: "src/server-hooks" } },
                paths: { base },
            },
        };
        "#,
    );
    assert!(custom.has_kit);
    assert_eq!(custom.effective_routes_dir(), Some("src/pages".into()));
    assert_eq!(
        custom.effective_base_path(),
        ConfigValue::Known("/portal".into())
    );
    assert_eq!(custom.warning_summary("svelte.config.js"), None);

    let empty_base = parse_cfg(r#"export default { kit: { paths: { base: "" } } };"#);
    assert_eq!(empty_base.effective_base_path(), ConfigValue::Absent);

    let bad_base = parse_cfg(r#"export default { kit: { paths: { base: process.env.BASE } } };"#);
    assert!(matches!(
        bad_base.effective_base_path(),
        ConfigValue::Unreadable(_)
    ));
    assert!(bad_base.warning_summary("svelte.config.js").is_some());

    let bad_routes = parse_cfg(r#"export default { kit: { files: { routes: compute() } } };"#);
    assert_eq!(bad_routes.effective_routes_dir(), None);
    assert!(bad_routes.warning_summary("svelte.config.js").is_some());

    let imported = parse_cfg(r#"import cfg from "./base.js"; export default cfg;"#);
    assert!(imported.unreadable_config.is_some());
    assert!(imported.warning_summary("svelte.config.js").is_some());

    let plain = parse_cfg(r#"export default { preprocess: [] };"#);
    assert!(!plain.has_kit);
    assert_eq!(plain.unreadable_config, None);
    assert_eq!(plain.warning_summary("svelte.config.js"), None);

    for bad in [
        r#"export default { kit: dynKit() };"#,
        r#"export default { kit: { ...other } };"#,
        r#"export default { kit: { files: dynFiles() } };"#,
        r#"export default { kit: { files: { ...other } } };"#,
        r#"export default { kit: { files: { hooks: dynHooks() } } };"#,
        r#"export default { kit: { files: { hooks: { ...other } } } };"#,
        r#"export default { kit: { paths: dynPaths() } };"#,
        r#"export default { kit: { paths: { ...other } } };"#,
        r#"export default { kit: { paths: { base: "no-leading-slash" } } };"#,
        r#"export default { kit: { paths: { base: "/trailing/" } } };"#,
        r#"export default { extensions: [...other], kit: {} };"#,
        r#"export default { extensions: [123], kit: {} };"#,
        r#"export default { kit: { moduleExtensions: "not-array" } };"#,
        r#"export default { kit: { files: { routes: "" } } };"#,
    ] {
        let cfg = parse_cfg(bad);
        assert!(cfg.has_kit, "{bad}");
        assert!(cfg.warning_summary("svelte.config.js").is_some(), "{bad}");
    }

    let custom_exts = parse_cfg(
        r#"
        export default {
            extensions: [".svelte", ".svx"],
            kit: {
                moduleExtensions: [".ts", ".mts"],
                files: { src: "app", params: "app/matchers" },
            },
        };
        "#,
    );
    assert_eq!(custom_exts.component_extensions(), vec![".svelte", ".svx"]);
    assert_eq!(custom_exts.module_extensions(), vec![".ts", ".mts"]);
    assert_eq!(
        custom_exts.effective_routes_dir(),
        Some("app/routes".into())
    );
    assert_eq!(
        custom_exts.effective_params_dir(),
        ConfigValue::Known("app/matchers".into())
    );
    assert!(custom_exts.has_custom_routing());
    let parsed_err = SvelteKitConfig::unreadable_parse(1);
    assert_eq!(parsed_err.effective_base_path(), ConfigValue::Unreadable(1));
    assert_eq!(parsed_err.effective_src_dir(), None);
    assert_eq!(parsed_err.effective_routes_dir(), None);
    assert!(matches!(
        parsed_err.effective_hooks().0,
        ConfigValue::Unreadable(1)
    ));
    assert!(matches!(
        parsed_err.effective_params_dir(),
        ConfigValue::Unreadable(1)
    ));
}

#[test]
fn unreadable_hooks_kit3_params_and_cascading_layout_reset() {
    let root = PathBuf::from("/repo");
    let routes = root.join("src/routes");
    let all: HashSet<PathBuf> = [
        "src/hooks.server.ts",
        "src/hooks.client.ts",
        "src/hooks.ts",
        "src/params.ts",
        "src/params/index.ts",
        "src/routes/+layout.svelte",
        "src/routes/(app)/+layout.svelte",
        "src/routes/(app)/nested/+layout@.svelte",
        "src/routes/(app)/nested/page/+page.svelte",
        "src/routes/items/[id=int]/+page.svelte",
    ]
    .into_iter()
    .map(|p| root.join(p))
    .collect();
    let cfg_unreadable = SvelteKitConfig::unreadable_parse(1);
    let hooks = collect_hook_files(&root, &cfg_unreadable, &all, true);
    assert!(hooks.contains(&root.join("src/hooks.server.ts")));
    assert!(hooks.contains(&root.join("src/hooks.client.ts")));
    assert!(hooks.contains(&root.join("src/hooks.ts")));
    let api_hooks = collect_hook_files(&root, &cfg_unreadable, &all, false);
    assert!(!api_hooks.contains(&root.join("src/hooks.client.ts")));

    let cfg = SvelteKitConfig::default();
    let root_files = collect_root_hooks_and_params(&root, &cfg, &all);
    assert!(root_files.contains(&root.join("src/params.ts")));
    assert!(root_files.contains(&root.join("src/params/index.ts")));
    let cascaded = collect_layout_and_hook_files(
        &root.join("src/routes/(app)/nested/page/+page.svelte"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(cascaded.contains(&root.join("src/routes/(app)/nested/+layout@.svelte")));
    assert!(!cascaded.contains(&root.join("src/routes/(app)/+layout.svelte")));
    assert!(cascaded.contains(&root.join("src/routes/+layout.svelte")));
    let item = collect_layout_and_hook_files(
        &root.join("src/routes/items/[id=int]/+page.svelte"),
        &routes,
        &root,
        &cfg,
        &all,
    );
    assert!(item.contains(&root.join("src/params.ts")));
}
