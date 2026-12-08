use super::{object_literal_property, LiteralProperty};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Expression, Statement};
use oxc_span::SourceType;

fn check(name: &str, target: &str, expected: &str) {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/value-flow-callback-bindings/fixture/object-methods.ts"
    ));
    let allocator = Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    for statement in &parsed.program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        let Declaration::VariableDeclaration(declaration) = &export.declaration else {
            continue;
        };
        for declarator in &declaration.declarations {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &declarator.id else {
                continue;
            };
            if id.name != name {
                continue;
            }
            let Some(init) = declarator.init.as_ref() else {
                panic!("missing initializer for {name}")
            };
            let Expression::ObjectExpression(object) = init.get_inner_expression() else {
                panic!("initializer for {name} is not an object")
            };
            let state = object_literal_property(object, target);
            let matched = match expected {
                "found" => matches!(state, LiteralProperty::Found(_)),
                "callable" => matches!(state, LiteralProperty::Callable(_)),
                "unresolved" => matches!(state, LiteralProperty::Unresolved),
                _ => unreachable!(),
            };
            assert!(matched, "{name}: {state:?}");
            return;
        }
    }
    panic!("missing object {name}");
}

#[test]
fn unrelated_object_methods_do_not_invalidate_destructured_callbacks() {
    check("unrelated", "cb", "found");
}

#[test]
fn matching_object_methods_bind_destructured_callbacks() {
    check("matching", "cb", "callable");
}

#[test]
fn object_accessors_keep_destructured_callbacks_unresolved() {
    check("accessor", "cb", "unresolved");
}

#[test]
fn computed_object_methods_keep_destructured_callbacks_unresolved() {
    check("computedUnknown", "cb", "unresolved");
}

#[test]
fn destructured_object_method_patterns_bind_callbacks() {
    let source = r#"
const { cb } = { cb() {} };
const { cb: renamed = () => {} } = { cb() {} };
const { cb: [nested] } = { cb() {} };
"#;
    let allocator = Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = crate::extract::extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    );
    assert!(facts
        .value_flow
        .callbacks
        .bindings
        .values()
        .any(|bindings| bindings.contains_key("cb")));
    assert!(facts
        .value_flow
        .callbacks
        .bindings
        .values()
        .any(|bindings| bindings.contains_key("renamed")));
}
