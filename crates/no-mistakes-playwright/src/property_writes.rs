use oxc_ast::ast::{CallExpression, Expression};

/// For built-in property writers the first argument is the object modified.
/// A named sibling property cannot replace the property being tracked.
pub(crate) fn mutates(call: &CallExpression<'_>, key: &str) -> bool {
    let mut found = false;
    written_keys(call, |name| found |= name.is_none_or(|name| name == key));
    found
}

/// Record each written key so selecting a nested config also notices a
/// replacement of its parent. An unknown key may target any selection.
pub(crate) fn written_keys(call: &CallExpression<'_>, mut record: impl FnMut(Option<&str>)) {
    use oxc_ast::ast::ObjectPropertyKind;
    let Some(method) = call.callee.get_inner_expression().as_member_expression() else {
        return;
    };
    let Expression::Identifier(owner) = method.object().get_inner_expression() else {
        return;
    };
    let name = method.static_property_name().and_then(|key| key.as_str());
    let mut sources = call.arguments.iter().skip(1);
    match (owner.name.as_str(), name) {
        ("Object", Some("assign" | "defineProperties")) => {
            let mut pending: Vec<_> = sources.map(|arg| arg.as_expression()).collect();
            while let Some(source) = pending.pop() {
                let Some(Expression::ObjectExpression(object)) =
                    source.map(Expression::get_inner_expression)
                else {
                    record(None);
                    continue;
                };
                for prop in &object.properties {
                    let key = match prop {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            crate::ast::property_key_name(&p.key)
                        }
                        ObjectPropertyKind::MethodProperty(p) => {
                            crate::ast::property_key_name(&p.key)
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push(Some(&spread.argument));
                            continue;
                        }
                    };
                    record(key.as_deref());
                }
            }
        }
        ("Object" | "Reflect", Some("defineProperty"))
        | ("Reflect", Some("set" | "deleteProperty")) => {
            record(
                match sources
                    .next()
                    .and_then(|a| a.as_expression())
                    .map(Expression::get_inner_expression)
                {
                    Some(Expression::StringLiteral(literal)) => literal.value.as_str(),
                    _ => None,
                },
            );
        }
        _ => {}
    }
}
