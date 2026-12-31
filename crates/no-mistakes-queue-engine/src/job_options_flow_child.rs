use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use oxc_ast::ast::{Expression, ObjectExpression};

pub(crate) enum ChildBinding<'a> {
    Object(&'a ObjectExpression<'a>),
    Mutated,
    Unknown,
}

pub(crate) fn resolve_child_binding<'a>(
    expr: &Expression<'a>,
    bindings: &ObjectBindings<'a>,
) -> ChildBinding<'a> {
    let Expression::Identifier(id) = expr.get_inner_expression() else {
        return ChildBinding::Unknown;
    };
    let mut id = id.as_ref();
    for _ in 0..=8 {
        let Some(binding) = bindings.lookup(id.name.as_str(), id.span.start) else {
            return ChildBinding::Unknown;
        };
        if bindings.is_mutated(binding.resolve_at) {
            return ChildBinding::Mutated;
        }
        let Some(value) = binding.value() else {
            return ChildBinding::Unknown;
        };
        match value.get_inner_expression() {
            Expression::ObjectExpression(object) => return ChildBinding::Object(object),
            Expression::Identifier(next) => id = next.as_ref(),
            _ => return ChildBinding::Unknown,
        }
    }
    ChildBinding::Unknown
}
