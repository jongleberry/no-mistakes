use super::IdentifierReferenceCollector;
use oxc_ast_visit::Visit;

#[test]
fn distinguishes_awaited_imports_from_awaited_calls_to_static_imports() {
    let root = crate::test_support::fixture_root("fetch-awaited-import");
    for (file, expected, reference) in [("app/page.ts", false, "load"), ("data.ts", true, "read")] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).expect("saved fixture");
        no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
            let mut collector = IdentifierReferenceCollector::default();
            collector.visit_program(program);
            assert_eq!(collector.has_awaited_import, expected, "{file}");
            assert!(collector.identifiers.contains(reference));
        })
        .expect("parse fixture");
    }
}
