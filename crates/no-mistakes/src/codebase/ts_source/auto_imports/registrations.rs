use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use std::collections::BTreeSet;

fn unwrap_expression<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}

fn options_object<'a>(expr: &'a Expression<'a>) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_expression(expr) {
        Expression::ObjectExpression(object) => Some(object),
        Expression::CallExpression(call) if call.callee.is_specific_id("defineComponent") => {
            match unwrap_expression(call.arguments.first()?.as_expression()?) {
                Expression::ObjectExpression(object) => Some(object),
                _ => None,
            }
        }
        _ => None,
    }
}

fn extend_from_options(options: &ObjectExpression<'_>, names: &mut BTreeSet<String>) {
    for property in &options.properties {
        let ObjectPropertyKind::ObjectProperty(option) = property else {
            continue;
        };
        if !option.key.is_specific_static_name("components") {
            continue;
        }
        let Expression::ObjectExpression(components) = unwrap_expression(&option.value) else {
            continue;
        };
        names.extend(components.properties.iter().filter_map(|entry| {
            let ObjectPropertyKind::ObjectProperty(component) = entry else {
                return None;
            };
            Some(component.key.static_name()?.as_str()?.to_owned())
        }));
    }
}

pub(super) fn local_components(semantic: &Semantic<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::ExportDefaultDeclaration(export) => {
                let Some(expr) = export.declaration.as_expression() else {
                    continue;
                };
                if let Some(options) = options_object(expr) {
                    extend_from_options(options, &mut names);
                }
            }
            AstKind::CallExpression(call) if call.callee.is_specific_id("defineOptions") => {
                if let Some(expr) = call.arguments.first().and_then(Argument::as_expression) {
                    if let Expression::ObjectExpression(options) = unwrap_expression(expr) {
                        extend_from_options(options, &mut names);
                    }
                }
            }
            _ => {}
        }
    }
    names
}
