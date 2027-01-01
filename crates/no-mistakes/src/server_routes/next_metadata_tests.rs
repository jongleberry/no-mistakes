use super::*;
use crate::server_routes::{analyze_project, ProjectReport};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn route_pairs(report: &ProjectReport) -> Vec<(&str, &str, String)> {
    report
        .routes
        .iter()
        .map(|route| {
            (
                route.file.as_str(),
                route.route.as_str(),
                format!("{:?}", route.framework),
            )
        })
        .collect()
}

#[test]
fn next_metadata_package_root_accounts_for_src_app() {
    assert_eq!(
        package_root_for_app(Path::new("/repo"), Path::new("/repo/web/src/app")),
        PathBuf::from("/repo/web")
    );
    assert_eq!(
        package_root_for_app(Path::new("/repo"), Path::new("/repo/web/app")),
        PathBuf::from("/repo/web")
    );
    assert_eq!(
        package_root_for_app(Path::new("/repo"), Path::new("/repo/app")),
        PathBuf::from("/repo")
    );
}

#[test]
fn next_metadata_modules_are_get_routes_without_becoming_pages() {
    let report = analyze_project(&fixture("next-metadata-routes"), None, &[]).unwrap();
    let routes = route_pairs(&report);

    for (file, generator) in [
        ("app/star/sitemap.ts", "generateSitemaps"),
        ("app/chain/icon.ts", "generateImageMetadata"),
    ] {
        assert!(
            !report.routes.iter().any(|route| route.file == file),
            "{file}"
        );
        assert!(
            report.diagnostics.iter().any(|diagnostic| {
                diagnostic.file == file
                    && diagnostic.message.contains(generator)
                    && diagnostic
                        .message
                        .contains("generates route ids at runtime")
            }),
            "{file}: {:?}",
            report.diagnostics
        );
    }
    for (file, specifier) in [
        ("app/missing/sitemap.ts", "./absent"),
        ("app/external/icon.ts", "synthetic-images"),
    ] {
        assert!(
            !report.routes.iter().any(|route| route.file == file),
            "{file}"
        );
        assert!(
            report.diagnostics.iter().any(|diagnostic| {
                diagnostic.file == file
                    && diagnostic.message.contains(specifier)
                    && !diagnostic.message.contains("generateSitemaps")
                    && !diagnostic.message.contains("generateImageMetadata")
            }),
            "{file}: {:?}",
            report.diagnostics
        );
    }
    for (file, route) in [
        ("app/plain/sitemap.ts", "/plain/sitemap.xml"),
        ("app/namespace/icon.ts", "/namespace/icon"),
        ("app/robots.ts", "/robots.txt"),
        ("app/manifest.ts", "/manifest.webmanifest"),
        ("app/sitemap.ts", "/sitemap.xml"),
        ("app/icon.tsx", "/icon"),
        ("app/apple-icon.ts", "/apple-icon"),
        ("app/blog/twitter-image.tsx", "/blog/twitter-image"),
        ("app/scripts/sitemap.js", "/scripts/sitemap.xml"),
        ("app/scripts/twitter-image.jsx", "/scripts/twitter-image"),
        (
            "app/(shop)/opengraph-image.png",
            "/opengraph-image-12nzgn.png",
        ),
        ("app/(shop)/icon1.png", "/icon1-12nzgn.png"),
        ("app/shop/[slug]/icon.png", "/shop/-/icon.png"),
        (
            "app/shop/partial-[slug]/icon.png",
            "/shop/partial--/icon.png",
        ),
        ("app/shop/[slug]/twitter-image.tsx", "/shop/*/twitter-image"),
        (
            "app/shop/[slug]/opengraph-video.mp4",
            "/shop/-/opengraph-video.mp4",
        ),
        ("app/favicon.ico", "/favicon.ico"),
        ("app/static/sitemap.xml", "/static/sitemap.xml"),
    ] {
        assert!(
            routes.contains(&(file, route, "Nextjs".to_string())),
            "missing {file} {route}: {routes:?}"
        );
    }
    for (file, route) in [
        ("app/blog/sitemap.ts", "/blog/sitemap.xml"),
        ("app/blog/opengraph-image.tsx", "/blog/opengraph-image"),
        ("app/nested/robots.ts", "/nested/robots.txt"),
        ("app/(shop)/robots.ts", "/robots.txt"),
        ("robots.ts", "/robots.txt"),
        ("app/_private/icon.png", "/icon.png"),
    ] {
        assert!(
            !routes.iter().any(|(found_file, found_route, _)| {
                found_file == &file && found_route == &route
            }),
            "unexpected {file} {route}: {routes:?}"
        );
    }
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.file == "app/blog/sitemap.ts"
            && diagnostic.message.contains("generateSitemaps")));
    assert!(report.diagnostics.iter().any(|diagnostic| diagnostic.file
        == "app/blog/opengraph-image.tsx"
        && diagnostic.message.contains("generateImageMetadata")));
}

#[test]
fn static_next_metadata_files_use_their_literal_addresses() {
    let report = analyze_project(&fixture("next-metadata-static"), None, &[]).unwrap();
    let routes = route_pairs(&report);

    for (file, route) in [
        ("app/robots.txt", "/robots.txt"),
        ("app/manifest.json", "/manifest.json"),
        ("app/manifest.webmanifest", "/manifest.webmanifest"),
        ("app/blog/sitemap.xml", "/blog/sitemap.xml"),
    ] {
        assert!(
            routes.contains(&(file, route, "Nextjs".to_string())),
            "missing {file} {route}: {routes:?}"
        );
    }
    assert!(!routes
        .iter()
        .any(|(_, route, _)| route == &"/nested/robots.txt"));
}

#[test]
fn next_metadata_routes_are_prefixed_by_base_path() {
    let report = analyze_project(&fixture("next-metadata-basepath"), None, &[]).unwrap();

    assert!(route_pairs(&report).contains(&(
        "web/src/app/robots.ts",
        "/docs/robots.txt",
        "Nextjs".to_string(),
    )));
}

#[test]
fn metadata_export_detection_survives_an_unrelated_server_route_filter() {
    let report = analyze_project(&fixture("next-metadata-server-filter"), None, &[]).unwrap();

    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.file == "app/blog/sitemap.ts"
            && diagnostic.message.contains("generateSitemaps")));
    assert!(!report
        .routes
        .iter()
        .any(|route| route.file == "app/blog/sitemap.ts"));
}

#[test]
fn an_inferred_package_fallback_does_not_make_root_robots_a_route() {
    let report = analyze_project(&fixture("next-metadata-inferred-fallback"), None, &[]).unwrap();
    let routes = route_pairs(&report);

    assert!(routes.contains(&("app/icon.png", "/icon.png", "Nextjs".to_string())));
    assert!(!routes
        .iter()
        .any(|(file, route, _)| file == &"robots.ts" && route == &"/robots.txt"));
}

#[path = "next_metadata_tests/head_and_omissions.rs"]
mod head_and_omissions;

#[test]
fn finite_registrations_and_configured_next_handlers() {
    use crate::codebase::ts_source::facts::react_analysis::ServerRouteProjectionFiles;
    use crate::server_routes::{
        analyze_project_with_prepared, prepare_analysis, routes_from_prepared_facts_with_catalog,
    };
    let root = fixture("finite-registrations");
    let prepared = prepare_analysis(&root, None).unwrap();
    let report = analyze_project_with_prepared(&prepared, &[]).unwrap();
    let apps = metadata_apps(
        &root,
        prepared.config.as_ref().unwrap(),
        &prepared.source_files,
    );
    let graph = routes_from_prepared_facts_with_catalog(
        &root,
        &prepared.tsconfig,
        None,
        ServerRouteProjectionFiles {
            route_files: &[root.join("api/index.ts")],
            all_files: &prepared.source_files,
            metadata_apps: &apps,
        },
        &prepared.facts,
        &prepared.session,
    );
    assert_eq!(graph.routes, report.routes);
    let mut sites = report
        .routes
        .iter()
        .map(|route| (route.method.as_str(), route.raw_path.as_str(), route.line))
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("get", "/a.txt", 6),
            ("get", "/b.txt", 6),
            ("get", "/bulletins/:id.md", 19),
            ("get", "/callback", 9),
            ("get", "/news.md", 10),
            ("get", "/one", 5),
            ("get", "/prefix/x", 8),
            ("get", "/prefix/y", 8),
            ("get", "/status", 1),
            ("get", "/two", 5),
            ("head", "/status", 2),
            ("post", "/entry", 7),
        ]
    );
    let mut warnings = report
        .diagnostics
        .iter()
        .filter(|warning| warning.file == "api/index.ts" && warning.message.contains("iteration"))
        .map(|warning| warning.line)
        .collect::<Vec<_>>();
    warnings.sort_unstable();
    assert_eq!(warnings, [11, 14, 17, 20, 21, 22]);
}
