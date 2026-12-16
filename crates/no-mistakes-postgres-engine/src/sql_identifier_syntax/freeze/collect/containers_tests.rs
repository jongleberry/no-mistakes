use super::{methods, unwrap_ts_wrappers, Expression, Field, Node, ObjectExpression, Tracker};
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn with_object(source: &str, test: impl FnOnce(&ObjectExpression<'_>)) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{source}");
    let Statement::ExpressionStatement(statement) = &parsed.program.body[0] else {
        panic!("expected expression statement");
    };
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(&statement.expression) else {
        panic!("expected object expression");
    };
    test(object);
}

#[test]
fn proto_methods_are_unknown_fields_and_function_methods_are_tracked() {
    with_object(
        "({ __proto__() {}, handler: function() {}, method() {}, plain: 1 });",
        |object| {
            let Node::Object(fields) = super::object(object) else {
                panic!("expected object node");
            };
            assert!(matches!(fields[0].0, Field::Unknown));
            assert!(matches!(fields[1].0, Field::Key(_)));

            let mut tracker = Tracker::default();
            methods(&mut tracker, object);
            assert_eq!(tracker.methods.len(), 3);
        },
    );
}

#[test]
fn unknown_keys_and_spreads_leave_existing_methods_untouched() {
    for source in [
        "({ [key]: 1, method() {} });",
        "({ [key]() {}, method() {} });",
        "({ ...source, method() {} });",
    ] {
        with_object(source, |object| {
            let mut tracker = Tracker::default();
            methods(&mut tracker, object);
            assert!(tracker.methods.is_empty());
        });
    }
}
