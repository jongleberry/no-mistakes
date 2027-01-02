use super::*;
use crate::fetch::types::CacheKind;
use oxc_ast_visit::Visit;
use std::path::Path;

#[test]
fn configured_imports_use_static_urls_and_respect_bindings() {
    let path = crate::test_support::fixture_root("fetch-http-helpers/client.ts");
    let source = std::fs::read_to_string(path).unwrap();
    let helpers = [
        HttpClientHelper {
            module: "@app/client".into(),
            export: "serverApi".into(),
            method: "get".into(),
            function: false,
            method_argument: None,
            url_argument: 0,
        },
        HttpClientHelper {
            module: "@app/client".into(),
            export: "serverApi".into(),
            method: "post".into(),
            function: false,
            method_argument: None,
            url_argument: 1,
        },
        HttpClientHelper {
            module: "@app/default".into(),
            export: "default".into(),
            method: "get".into(),
            function: false,
            method_argument: None,
            url_argument: 0,
        },
    ];
    no_mistakes_ts_facts::ast::with_program(Path::new("client.ts"), &source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "client.ts", false, false);
        visitor.configure_helpers(program, &helpers);
        visitor.visit_program(program);
        let paths: Vec<_> = visitor
            .fetches
            .iter()
            .map(|fetch| fetch.path.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "/api/users",
                "/api/save",
                "/api/default",
                "/api/*",
                "/api/native"
            ]
        );
        assert_eq!(visitor.fetches[0].cache_kind, CacheKind::ReactCache);
        assert_eq!(visitor.fetches[1].method, "POST");

        let mut helpers_only = FetchVisitor::new(source, "client.ts", false, false);
        helpers_only.helpers_only = true;
        helpers_only.configure_helpers(program, &helpers);
        assert!(helpers_only.has_helper_references());
        helpers_only.visit_program(program);
        let helper_paths: Vec<_> = helpers_only
            .fetches
            .iter()
            .map(|fetch| fetch.path.as_str())
            .collect();
        assert_eq!(
            helper_paths,
            ["/api/users", "/api/save", "/api/default", "/api/*"]
        );
    })
    .unwrap();
}
