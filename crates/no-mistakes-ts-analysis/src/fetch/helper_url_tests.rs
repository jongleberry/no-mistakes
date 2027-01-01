use super::collect_const_url_bindings;
use crate::fetch::helpers::HttpClientHelper;
use crate::fetch::types::SkippedHttpHelperReason;
use crate::fetch::visitor::FetchVisitor;
use oxc_ast_visit::Visit;
use oxc_semantic::SemanticBuilder;
use std::path::Path;

#[test]
fn resolves_template_literals_and_const_bindings_and_skips_unprefixed() {
    let path = crate::test_support::fixture_root("fetch-http-helpers/templates-and-consts.ts");
    let source = std::fs::read_to_string(path).unwrap();
    let helpers = [HttpClientHelper {
        module: "@app/client".into(),
        export: "serverApi".into(),
        method: "get".into(),
        function: false,
        method_argument: None,
        url_argument: 0,
    }];
    no_mistakes_ts_facts::ast::with_program(
        Path::new("templates-and-consts.ts"),
        &source,
        |program, source| {
            let built = SemanticBuilder::new().build(program);
            let (bindings, _) = collect_const_url_bindings(program, built.semantic.scoping());
            assert!(!bindings.is_empty());
            let mut visitor = FetchVisitor::new(source, "templates-and-consts.ts", false, false);
            visitor.helpers_only = true;
            visitor.configure_helpers_with_scoping(program, &helpers, built.semantic.scoping());
            visitor.visit_program(program);
            let paths: Vec<_> = visitor.fetches.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(
                paths,
                vec![
                    "/v1/orders",
                    "/v1/orders/summary",
                    "/v1/orders/*",
                    "/v1/orders/*/items/*",
                    "/v1/orders",
                    "/",
                    "/v1/literal/*",
                    "/v1/paren",
                    "https://example.test/v1/orders",
                ]
            );
            let skipped: Vec<_> = visitor
                .skipped_helpers
                .into_iter()
                .map(|s| s.reason)
                .collect();
            assert_eq!(
                skipped,
                vec![
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::DynamicUrl,
                    SkippedHttpHelperReason::NonRootRelativeUrl,
                    SkippedHttpHelperReason::UnsupportedUrl,
                    SkippedHttpHelperReason::UnsupportedUrl,
                ]
            );
        },
    )
    .unwrap();
}
