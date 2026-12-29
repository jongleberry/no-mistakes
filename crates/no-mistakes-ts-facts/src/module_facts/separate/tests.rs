#[test]
fn separate_namespaces_keep_annotations_and_calls_on_their_declarations() {
    let path = crate::test_support::rule_fixture_root("production-exports-only-used-by-tests")
        .join("separate-namespaces")
        .join("tests")
        .join("bindings.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let parsed = crate::ast::parse(&path, &allocator, &source, oxc_span::SourceType::ts());
    let facts = super::super::extract_with_arguments(&parsed.program, false);
    assert!(facts.diagnostics.is_empty(), "{:?}", facts.diagnostics);
    let import = &facts.bindings[facts.imports[0].bindings[0].binding_id];
    assert!(import.imported && import.type_only);
    assert_eq!(import.references.len(), 1);
    assert!(import.references[0].type_only);
    let function = facts
        .bindings
        .iter()
        .find(|b| b.name == "Label" && b.runtime)
        .unwrap();
    assert!(!function.imported);
    assert_eq!(function.references.len(), 1);
    assert!(function.references[0].runtime);
}
