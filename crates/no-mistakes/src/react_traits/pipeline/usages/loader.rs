//! Read only single-result loaders. Branches and overrides remain uncertain.
use crate::react_traits::analyze::same_file::{imported, loaded, returned};
use oxc_ast::ast::{
    BindingPattern, Expression, ObjectPropertyKind, Statement, VariableDeclarationKind,
};

pub(super) fn target(loader: &Expression<'_>, dynamic: bool) -> Option<(String, String)> {
    let loader = loader.get_inner_expression();
    let loader = if dynamic && matches!(loader, Expression::ObjectExpression(_)) {
        field(loader, "loader")?
    } else {
        loader
    };
    loaded(loader).or_else(|| selected(loader))
}

fn field<'a, 'b>(expr: &'b Expression<'a>, name: &str) -> Option<&'b Expression<'a>> {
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

fn selected(loader: &Expression<'_>) -> Option<(String, String)> {
    let Some(body) = returned(loader) else {
        return local(loader);
    };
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
            let BindingPattern::ObjectPattern(pattern) = &params.items.first()?.pattern else {
                return None;
            };
            let picked = returned(callback)?;
            let Expression::Identifier(id) = field(picked, "default").unwrap_or(picked) else {
                return None;
            };
            let prop = pattern.properties.iter().find(|prop| {
                matches!(&prop.value, BindingPattern::BindingIdentifier(local) if local.name == id.name)
            })?;
            Some((source, prop.key.static_name()?.into_cow_str()?.into_owned()))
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

fn local(loader: &Expression<'_>) -> Option<(String, String)> {
    let body = match loader {
        Expression::ArrowFunctionExpression(f) => f.get_function_body()?,
        Expression::FunctionExpression(f) => f.body.as_ref()?,
        _ => return None,
    };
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
    let name = decl.id.get_binding_identifier()?.name;
    let Expression::StaticMemberExpression(member) = ret.argument.as_ref()?.get_inner_expression()
    else {
        return None;
    };
    let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
        return None;
    };
    if receiver.name != name {
        return None;
    }
    Some((
        awaited(decl.init.as_ref()?)?,
        member.property.name.to_string(),
    ))
}
