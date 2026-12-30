#[test]
fn separate_namespaces_keep_annotations_and_calls_on_their_declarations() {
    let path = crate::test_support::rule_fixture_root("production-exports-only-used-by-tests")
        .join("separate-namespaces")
        .join("tests")
        .join("bindings.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let parsed = crate::ast::parse(&path, &allocator, &source, oxc_span::SourceType::ts());
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .with_check_syntax_error(true)
        .build(&parsed.program);
    let scoping = built.semantic.scoping();
    let label = scoping
        .symbol_ids()
        .find(|&id| scoping.symbol_name(id) == "Label")
        .unwrap();
    let (type_span, value_span) = super::origins(&built.semantic, label).unwrap();
    assert!(type_span.end < value_span.start);
    let facts = super::super::extract_from_semantic(&built.semantic, &built.diagnostics, false);
    assert!(facts.diagnostics.is_empty(), "{:?}", facts.diagnostics);
    let import = &facts.bindings[facts.imports[0].bindings[0].binding_id];
    assert_eq!(import.span.start, type_span.start);
    assert!(import.imported && import.type_only);
    assert_eq!(import.references.len(), 2);
    assert!(import.references.iter().all(|r| r.type_only && !r.runtime));
    assert!(import
        .references
        .iter()
        .any(|r| { source[..r.span.start as usize].ends_with("typeof make<") }));
    let function = facts
        .bindings
        .iter()
        .find(|b| b.name == "Label" && b.runtime)
        .unwrap();
    assert_eq!(function.span.start, value_span.start);
    assert!(!function.imported);
    assert_eq!(function.references.len(), 3);
    for reference in &function.references {
        let prefix = &source[..reference.span.start as usize];
        let query = prefix.ends_with("typeof ");
        assert_eq!(reference.type_only, query);
        assert_eq!(reference.runtime, !query);
    }
    assert_eq!(
        function.references.iter().filter(|r| r.type_only).count(),
        2
    );
}
