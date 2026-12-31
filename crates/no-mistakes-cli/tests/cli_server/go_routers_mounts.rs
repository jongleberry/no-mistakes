use super::routes;

#[test]
fn chi_nested_mount_between_mounts_keeps_local_and_factory_children() {
    let (rows, warnings) = routes("go-chi-nested-mount-between");
    let expected = [
        ("GET", "/a/cross-file/factory"),
        ("GET", "/a/cross-saved/saved-factory"),
        ("GET", "/a/local/after"),
        ("GET", "/a/local/before"),
        ("GET", "/a/same-file/same"),
        ("GET", "/b/cross-file/factory"),
        ("GET", "/b/cross-saved/saved-factory"),
        ("GET", "/b/local/after"),
        ("GET", "/b/local/before"),
        ("GET", "/b/same-file/same"),
        ("GET", "/ok/sub/dyn-x"),
        ("GET", "/sub/dyn-x"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    for site in ["app.go:28", "app.go:31"] {
        assert!(warnings.contains(site), "missing {site}: {warnings}");
    }
    assert_eq!(
        warnings.matches("warning:").count(),
        2,
        "unexpected warnings: {warnings}"
    );
}

#[test]
fn chi_shadow_mount_isolates_inner_block_and_param_redeclarations() {
    let (rows, warnings) = routes("go-chi-shadow-mount");
    let expected = [
        ("GET", "/a/outer"),
        ("GET", "/a/outer-in-if"),
        ("GET", "/b/outer"),
        ("GET", "/b/outer-in-if"),
        ("GET", "/in-short/shadow-short"),
        ("GET", "/in-var/shadow-var"),
        ("GET", "/other/closure-shadow"),
        ("GET", "/unrelated/param-shadow"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    assert!(
        !warnings.contains("warning:"),
        "unexpected warnings: {warnings}"
    );
}

#[test]
fn chi_factory_multi_mount_keeps_factory_routes_isolated_from_caller() {
    let (rows, warnings) = routes("go-chi-factory-multi-mount");
    let expected = [
        ("GET", "/api/b/x"),
        ("GET", "/api/x"),
        ("GET", "/c1/caller"),
        ("GET", "/c2/caller"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    assert!(
        !warnings.contains("warning:"),
        "unexpected warnings: {warnings}"
    );
}

#[test]
fn chi_reassign_cycle_terminates_without_stale_parent_links() {
    let (rows, warnings) = routes("go-chi-reassign-cycle");
    let expected = [
        ("GET", "/a/b/back/late"),
        ("GET", "/new/late"),
        ("GET", "/sa/sb/sback/slate"),
        ("GET", "/snew/slate"),
    ]
    .map(|(m, p)| (m.to_owned(), p.to_owned()))
    .to_vec();
    assert_eq!(rows, expected);
    assert!(
        !warnings.contains("warning:"),
        "unexpected warnings: {warnings}"
    );
}
