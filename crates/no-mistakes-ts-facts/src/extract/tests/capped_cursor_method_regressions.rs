use super::*;

#[test]
fn cursor_object_keys_accept_static_methods() {
    let source = "const value = { method() {}, other: cursor };";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("declaration")
    };
    let Some(expression) = declaration.declarations[0].init.as_ref() else {
        panic!("object")
    };
    assert!(matches!(expression, Expression::ObjectExpression(_)));
    let mut keys = FxHashSet::default();
    assert!(cursor_object_keys(expression, &mut keys));
    assert!(keys.contains("method"));
    assert!(cursor_argument_reads(expression, "cursor"));
}
