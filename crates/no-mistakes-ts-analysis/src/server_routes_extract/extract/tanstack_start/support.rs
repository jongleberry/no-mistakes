use super::super::helpers::const_string;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, Declaration, Expression, FunctionBody, ObjectExpression, ObjectPropertyKind,
    Program, Statement, VariableDeclarationKind,
};
use std::collections::HashMap;

pub(super) const MAX_CONST_DEPTH: usize = 4;

pub(super) fn collect_top_level_consts<'a>(
    program: &'a Program<'a>,
) -> HashMap<&'a str, &'a Expression<'a>> {
    let mut consts = HashMap::new();
    for stmt in &program.body {
        let decl = match stmt {
            Statement::VariableDeclaration(decl) => Some(decl.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => Some(decl.as_ref()),
                _ => None,
            },
            _ => None,
        };
        if let Some(decl) = decl.filter(|d| matches!(d.kind, VariableDeclarationKind::Const)) {
            for item in &decl.declarations {
                if let (oxc_ast::ast::BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&item.id, &item.init)
                {
                    consts.insert(id.name.as_str(), init);
                }
            }
        }
    }
    consts
}

pub(super) fn resolve_const<'a>(
    mut expr: &'a Expression<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    for _ in 0..MAX_CONST_DEPTH {
        let inner = unwrap_ts_wrappers(expr);
        match inner {
            Expression::Identifier(id) => {
                let Some(next) = consts.get(id.name.as_str()) else {
                    return inner;
                };
                expr = next;
            }
            _ => return inner,
        }
    }
    unwrap_ts_wrappers(expr)
}

pub(super) fn static_key_name(
    key: &oxc_ast::ast::PropertyKey<'_>,
    consts: &HashMap<&str, &Expression<'_>>,
) -> Option<String> {
    if let Some(name) = property_key_name(key) {
        return Some(name.into_owned());
    }
    const_string(resolve_const(key.as_expression()?, consts))
}

pub(super) fn find_object_prop<'a>(
    obj: &'a ObjectExpression<'a>,
    name: &str,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
    depth: usize,
) -> Option<&'a Expression<'a>> {
    if depth >= MAX_CONST_DEPTH {
        return None;
    }
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(entry)
                if static_key_name(&entry.key, consts).as_deref() == Some(name) =>
            {
                return Some(&entry.value);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Expression::ObjectExpression(inner) = resolve_const(&spread.argument, consts)
                {
                    if let Some(found) = find_object_prop(inner, name, consts, depth + 1) {
                        return Some(found);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn inspect_server_object<'a>(
    obj: &'a ObjectExpression<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
    depth: usize,
) -> (Option<&'a Expression<'a>>, Vec<u32>) {
    let mut handlers = None;
    let mut warnings = Vec::new();
    collect_server_object(obj, consts, depth, &mut handlers, &mut warnings);
    (handlers, warnings)
}

fn collect_server_object<'a>(
    obj: &'a ObjectExpression<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
    depth: usize,
    handlers: &mut Option<&'a Expression<'a>>,
    warnings: &mut Vec<u32>,
) {
    if depth >= MAX_CONST_DEPTH {
        return;
    }
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(entry) => {
                match static_key_name(&entry.key, consts).as_deref() {
                    Some("handlers") => *handlers = Some(&entry.value),
                    Some(_) => {}
                    None => warnings.push(entry.span.start),
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                if static_key_name(&method.key, consts).is_none() {
                    warnings.push(method.span.start);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match resolve_const(&spread.argument, consts) {
                    Expression::ObjectExpression(inner) => {
                        collect_server_object(inner, consts, depth + 1, handlers, warnings);
                    }
                    _ => warnings.push(spread.span.start),
                }
            }
        }
    }
}

pub(super) fn unwrap_handlers_object<'a>(
    expr: &'a Expression<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    match resolve_const(expr, consts) {
        Expression::ObjectExpression(obj) => Some(obj),
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => returned_handlers_object(body, consts),
            body => unwrap_create_handlers_or_object(body.to_expression(), consts),
        },
        Expression::FunctionExpression(func) => func
            .body
            .as_deref()
            .and_then(|body| returned_handlers_object(body, consts)),
        other => unwrap_create_handlers_or_object(other, consts),
    }
}

fn returned_handlers_object<'a>(
    body: &'a FunctionBody<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    body.statements.iter().find_map(|stmt| match stmt {
        Statement::ReturnStatement(ret) => ret
            .argument
            .as_ref()
            .and_then(|arg| unwrap_create_handlers_or_object(arg, consts)),
        _ => None,
    })
}

pub(super) fn unwrap_create_handlers_or_object<'a>(
    expr: &'a Expression<'a>,
    consts: &HashMap<&'a str, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    match resolve_const(expr, consts) {
        Expression::ObjectExpression(obj) => Some(obj),
        Expression::CallExpression(call)
            if matches!(
                unwrap_ts_wrappers(&call.callee),
                Expression::Identifier(id) if id.name == "createHandlers"
            ) =>
        {
            let arg = call.arguments.first()?.as_expression()?;
            match resolve_const(arg, consts) {
                Expression::ObjectExpression(obj) => Some(obj),
                _ => None,
            }
        }
        _ => None,
    }
}
