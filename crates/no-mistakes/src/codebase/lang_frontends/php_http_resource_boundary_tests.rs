use super::route_pairs;

#[test]
fn laravel_resource_scans_preserve_whole_statements_and_entries() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/php-routes/static-resource-boundaries.php",
    ));
    let routes = route_pairs(source);
    assert_eq!(routes.len(), 33, "{routes:?}");
    for (prefix, count) in [
        ("/photos/:photo/comments", 7),
        ("/widgets", 1),
        ("/documents", 7),
        ("/empty-options", 7),
        ("/reports", 1),
        ("/archives", 5),
        ("/exports", 5),
    ] {
        assert_eq!(
            routes
                .iter()
                .filter(|(path, _)| path.starts_with(prefix))
                .count(),
            count,
            "{prefix}: {routes:?}",
        );
    }
    assert!(routes.contains(&("/widgets/:widget".into(), "WidgetController.show".into())));
    assert!(routes.contains(&("/reports".into(), "ReportController.index".into())));
}
