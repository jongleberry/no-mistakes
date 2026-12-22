use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};

// Whether the value of `expr` holds the items that `has` names hold.
pub(super) fn transfers(expr: &Expression<'_>, has: &dyn Fn(&str) -> bool) -> bool {
    let any = |e: &Expression<'_>| transfers(e, has);
    match unwrap_ast(expr) {
        Expression::Identifier(v) => has(&v.name),
        // A count is computed from the items without holding them.
        Expression::StaticMemberExpression(m) => {
            !matches!(m.property.name.as_str(), "length" | "size") && any(&m.object)
        }
        Expression::ComputedMemberExpression(m) => any(&m.object),
        Expression::ArrayExpression(a) => a.elements.iter().any(|e| match e {
            oxc_ast::ast::ArrayExpressionElement::SpreadElement(s) => any(&s.argument),
            e => e.as_expression().is_some_and(any),
        }),
        Expression::ObjectExpression(o) => o.properties.iter().any(|p| match p {
            ObjectPropertyKind::SpreadProperty(s) => any(&s.argument),
            ObjectPropertyKind::ObjectProperty(p) => any(&p.value),
            ObjectPropertyKind::MethodProperty(_) => false,
        }),
        Expression::ConditionalExpression(c) => any(&c.consequent) || any(&c.alternate),
        Expression::LogicalExpression(l) => any(&l.left) || any(&l.right),
        Expression::AwaitExpression(a) => any(&a.argument),
        Expression::NewExpression(n) => {
            matches!(&n.callee, Expression::Identifier(c) if matches!(c.name.as_str(), "Map" | "Set" | "Array"))
                && arguments(&n.arguments, has)
        }
        Expression::CallExpression(c) => call(c, has),
        _ => false,
    }
}

pub(super) fn arguments(args: &[Argument<'_>], has: &dyn Fn(&str) -> bool) -> bool {
    args.iter().any(|a| match a {
        Argument::SpreadElement(s) => transfers(&s.argument, has),
        a => a.as_expression().is_some_and(|e| transfers(e, has)),
    })
}

fn call(c: &CallExpression<'_>, has: &dyn Fn(&str) -> bool) -> bool {
    let Expression::StaticMemberExpression(m) = unwrap_ast(&c.callee) else {
        return matches!(&c.callee, Expression::Identifier(f) if f.name == "structuredClone")
            && arguments(&c.arguments, has);
    };
    let method = m.property.name.as_str();
    match unwrap_ast(&m.object) {
        Expression::Identifier(o) if o.name == "Object" => {
            matches!(method, "entries" | "values" | "assign" | "fromEntries")
                && arguments(&c.arguments, has)
        }
        Expression::Identifier(o) if o.name == "Array" => {
            method == "from" && arguments(&c.arguments, has)
        }
        object => match method {
            "concat" => transfers(object, has) || arguments(&c.arguments, has),
            "slice" | "flat" | "values" | "entries" | "pop" | "shift" => transfers(object, has),
            _ => false,
        },
    }
}
