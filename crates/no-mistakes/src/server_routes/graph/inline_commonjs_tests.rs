use super::analyze_project;
use crate::server_routes::tests::fixture;

#[test]
fn inline_commonjs_router_checks_every_argument_after_the_prefix() {
    let root = fixture("inline-middleware");
    let all = analyze_project(&root, None, &[]).unwrap();
    let paths: Vec<_> = all.routes.iter().map(|r| r.route.as_str()).collect();
    assert_eq!(paths, ["/market/bolts", "/orders", "/market/drills"]);
    assert!(all.diagnostics.is_empty());
    for route in all.routes {
        let selected = analyze_project(&root, None, std::slice::from_ref(&route.file)).unwrap();
        assert_eq!(selected.routes, [route]);
        assert!(selected.diagnostics.is_empty());
    }
}

#[test]
fn inline_commonjs_router_preserves_identifier_ancestors() {
    let root = fixture("inline-identifier");
    let all = analyze_project(&root, None, &[]).unwrap();
    let selected = analyze_project(&root, None, &["goods.js".into()]).unwrap();
    assert!(all.routes.iter().any(|r| r.route == "/api/items/bolts"));
    assert_eq!(selected.routes, all.routes);
    assert_eq!(selected.diagnostics, all.diagnostics);
}

#[test]
fn inline_commonjs_router_keeps_the_selected_child_prefix_warning() {
    let root = fixture("inline-prefix");
    let all = analyze_project(&root, None, &[]).unwrap();
    let selected = analyze_project(&root, None, &["goods.js".into()]).unwrap();
    assert_eq!(all.diagnostics.len(), 1);
    let warning = &all.diagnostics[0];
    assert_eq!(warning.file, "shop.js");
    assert_eq!(warning.line, 4);
    assert_eq!(warning.message, "Cannot resolve CommonJS mount prefix");
    assert_eq!(selected.diagnostics, all.diagnostics);
    assert_eq!(selected.routes, all.routes);
    assert_eq!(selected.routes[0].route, "/bolts");
}

#[test]
fn inline_commonjs_router_skips_required_middleware_functions() {
    let root = fixture("inline-auth");
    let all = analyze_project(&root, None, &[]).unwrap();
    assert!(all.diagnostics.is_empty(), "{:?}", all.diagnostics);
    assert_eq!(all.routes.len(), 1);
    assert_eq!(all.routes[0].route, "/market/bolts");
    let parent = analyze_project(&root, None, &["shop.js".into()]).unwrap();
    assert!(parent.routes.is_empty());
    assert_eq!(parent.diagnostics, all.diagnostics);
}
