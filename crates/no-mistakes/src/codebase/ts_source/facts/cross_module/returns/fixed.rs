use super::function;
use crate::codebase::ts_source::facts::cross_module::jsx::{Attribute, Shape};
use oxc_ast::{
    ast::{Expression, ObjectPropertyKind},
    AstKind,
};
use oxc_semantic::Semantic;

pub(super) fn shape<'a, 's>(
    expr: &Expression<'_>,
    semantic: &impl Fn() -> &'s Semantic<'a>,
) -> Option<Shape>
where
    'a: 's,
{
    match expr.get_inner_expression() {
        Expression::ConditionalExpression(branch) => Some(Shape::Alternatives(Box::new([
            object(&branch.consequent, None)?,
            object(&branch.alternate, None)?,
        ]))),
        Expression::CallExpression(_) => local(expr, semantic()),
        _ => object(expr, Some(semantic)),
    }
}

// Resolve just one stable function declaration. Its result must itself be
// a literal, so recursion and mutually importing wrappers stop here.
fn local(expr: &Expression<'_>, semantic: &Semantic<'_>) -> Option<Shape> {
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return None;
    };
    let scopes = semantic.scoping();
    let symbol = scopes.get_reference(id.reference_id.get()?).symbol_id()?;
    if call.optional
        || scopes.symbol_is_mutated(symbol)
        || !scopes.symbol_redeclarations(symbol).is_empty()
        || semantic.nodes().is_empty()
    {
        return None;
    }
    let AstKind::Function(f) = semantic.symbol_declaration(symbol).kind() else {
        return None;
    };
    if !f.is_function_declaration() {
        return None;
    }
    object(function(f)?, None)
}

fn object<'a, 's>(
    expr: &Expression<'_>,
    semantic: Option<&dyn Fn() -> &'s Semantic<'a>>,
) -> Option<Shape>
where
    'a: 's,
{
    let Expression::ObjectExpression(obj) = expr.get_inner_expression() else {
        return None;
    };
    let mut keys = Vec::new();
    for property in &obj.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => {
                let name = prop.key.static_name()?;
                let key = name.as_str()?;
                if prop.key.is_computed() || key == "__proto__" {
                    return None;
                }
                keys.push(Attribute::Key(key.to_owned()));
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let Shape::Object(inner) = local(&spread.argument, semantic?())? else {
                    return None;
                };
                keys.extend(inner);
            }
            _ => return None,
        }
    }
    Some(Shape::Object(keys))
}
