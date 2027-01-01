use super::{analyze_project, fixture};

#[test]
fn unresolved_next_base_path_omits_metadata_routes_with_a_diagnostic() {
    let report = analyze_project(&fixture("next-metadata-basepath-unresolved"), None, &[]).unwrap();

    assert!(report.routes.is_empty(), "{report:?}");
    assert!(
        report.diagnostics.iter().any(|diagnostic| {
            diagnostic.file == "web/src/app/robots.ts"
                && diagnostic
                    .message
                    .contains("basePath cannot be statically resolved")
                && diagnostic.message.contains("the route is omitted")
        }),
        "{report:?}"
    );
}

#[test]
fn next_metadata_omissions_distinguish_generators_from_unreadable_inputs() {
    let report = analyze_project(&fixture("next-metadata-omissions"), None, &[]).unwrap();
    let robots = report
        .routes
        .iter()
        .find(|route| route.file == "app/robots.ts")
        .expect("app/robots.ts route");
    assert_eq!(robots.method, "get");
    assert!(robots.implicit_head);

    for (file, generator) in [
        ("app/direct/sitemap.ts", "generateSitemaps"),
        ("app/forwarded/icon.ts", "generateImageMetadata"),
        ("app/mixed/sitemap.ts", "generateSitemaps"),
    ] {
        assert!(!report.routes.iter().any(|r| r.file == file), "{file}");
        assert!(
            report.diagnostics.iter().any(|d| d.file == file
                && d.message.contains(generator)
                && d.message.contains("generates route ids at runtime")),
            "{file}: {:?}",
            report.diagnostics
        );
    }
    for (file, needle, forbidden) in [
        (
            "app/alias/icon.ts",
            "export * from \"@/lib/icons\"",
            "generateImageMetadata",
        ),
        (
            "app/indirect-missing/sitemap.ts",
            "export * from \"./absent\"",
            "generateSitemaps",
        ),
        (
            "app/broken/sitemap.ts",
            "could not parse `app/broken/sitemap.ts`",
            "generateSitemaps",
        ),
        (
            "app/broken-star/icon.ts",
            "could not parse `src/unparseable.ts`",
            "generateImageMetadata",
        ),
    ] {
        assert!(!report.routes.iter().any(|r| r.file == file), "{file}");
        assert!(
            report.diagnostics.iter().any(|d| d.file == file
                && d.message.contains(needle)
                && !d.message.contains(forbidden)),
            "{file}: {:?}",
            report.diagnostics
        );
    }
    assert!(report.diagnostics.iter().any(|d| {
        d.file == "app/indirect-missing/sitemap.ts" && d.message.contains("src/broken-barrel.ts")
    }));
}

#[test]
fn next_metadata_head_routes_do_not_emit_separate_head_entries() {
    let report = analyze_project(&fixture("next-metadata-head"), None, &[]).unwrap();
    let robots: Vec<_> = report
        .routes
        .iter()
        .filter(|route| route.file == "app/robots.ts")
        .collect();
    assert_eq!(robots.len(), 1, "{robots:?}");
    assert_eq!(robots[0].method, "get");
    assert!(robots[0].implicit_head);
    assert!(report
        .routes
        .iter()
        .any(|r| r.file == "server/health-get.ts" && r.method == "get"));
    assert!(report
        .routes
        .iter()
        .any(|r| r.file == "server/health-head.ts" && r.method == "head"));
}
