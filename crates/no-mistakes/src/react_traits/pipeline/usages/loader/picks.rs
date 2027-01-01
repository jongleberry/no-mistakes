//! Read the selected export only when it comes from the imported binding.
use super::Target;
use crate::react_traits::analyze::same_file::{imported, returned};
use oxc_ast::ast::{
    BindingPattern, Expression, FunctionBody, ObjectPropertyKind, Statement,
    VariableDeclarationKind,
};

pub(super) fn field<'a, 'b>(expr: &'b Expression<'a>, name: &str) -> Option<&'b Expression<'a>> {
    let Expression::ObjectExpression(object) = expr else {
        return None;
    };
    let mut found = None;
    for item in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return None;
        };
        if prop.key.static_name()? == name {
            if found.is_some() {
                return None;
            }
            found = Some(prop.value.get_inner_expression());
        }
    }
    found
}

pub(super) fn selected(body: &Expression<'_>) -> Option<Target> {
    match body {
        Expression::StaticMemberExpression(member) => {
            Some((awaited(&member.object)?, member.property.name.to_string()))
        }
        Expression::AwaitExpression(_) => Some((awaited(body)?, "default".into())),
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(member) = &call.callee else {
                return None;
            };
            if member.property.name != "then" {
                return None;
            }
            let source = imported(&member.object)?;
            let callback = call
                .arguments
                .first()?
                .as_expression()?
                .get_inner_expression();
            let params = match callback {
                Expression::ArrowFunctionExpression(f) => &f.params,
                Expression::FunctionExpression(f) => &f.params,
                _ => return None,
            };
            let pattern = &params.items.first()?.pattern;
            Some((source, picked(pattern, returned(callback)?)?))
        }
        _ => None,
    }
}

fn picked(pattern: &BindingPattern<'_>, value: &Expression<'_>) -> Option<String> {
    match (pattern, field(value, "default").unwrap_or(value)) {
        (BindingPattern::ObjectPattern(object), Expression::Identifier(id)) => {
            let prop = object.properties.iter().find(|prop| {
                matches!(&prop.value, BindingPattern::BindingIdentifier(local) if local.name == id.name)
            })?;
            Some(prop.key.static_name()?.into_cow_str()?.into_owned())
        }
        (BindingPattern::BindingIdentifier(name), Expression::StaticMemberExpression(member)) => {
            let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
                return None;
            };
            (receiver.name == name.name).then(|| member.property.name.to_string())
        }
        _ => None,
    }
}

fn awaited(expr: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(wait) = expr.get_inner_expression() else {
        return None;
    };
    imported(&wait.argument)
}

pub(super) fn local(body: &FunctionBody<'_>) -> Option<Target> {
    let [Statement::VariableDeclaration(vars), Statement::ReturnStatement(ret)] =
        body.statements.as_slice()
    else {
        return None;
    };
    if vars.kind != VariableDeclarationKind::Const {
        return None;
    }
    let [decl] = vars.declarations.as_slice() else {
        return None;
    };
    Some((
        awaited(decl.init.as_ref()?)?,
        picked(&decl.id, ret.argument.as_ref()?.get_inner_expression())?,
    ))
}
