use super::object_values::{parse_object_values_flat, ObjectValuesCall};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Declaration, Expression, ObjectPropertyKind, Program,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_semantic::Scoping;
use std::collections::HashSet;

/// Inner `Object.values(...)` call spans inside valid top-level `const`
/// `Object.values(X).flat()` initializers or array spreads, so mutation tracking
/// does not treat reading `X` there as escaping `X` to an unknown callee.
pub(super) fn safe_object_values_spans(program: &Program<'_>, scoping: &Scoping) -> HashSet<u32> {
    let mut spans = HashSet::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::VariableDeclaration(decl) => Some(decl),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => Some(decl),
                _ => None,
            },
            _ => None,
        };
        if let Some(decl) = decl {
            collect_decl_spans(decl, scoping, &mut spans);
        }
    }
    spans
}

fn collect_decl_spans(decl: &VariableDeclaration<'_>, scoping: &Scoping, spans: &mut HashSet<u32>) {
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &decl.declarations {
        if let (BindingPattern::BindingIdentifier(_), Some(init)) =
            (&declarator.id, &declarator.init)
        {
            collect_expr_spans(init, scoping, spans);
        }
    }
}

fn collect_expr_spans(expr: &Expression<'_>, scoping: &Scoping, spans: &mut HashSet<u32>) {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                if let ArrayExpressionElement::SpreadElement(spread) = element {
                    collect_valid_values_span(&spread.argument, scoping, spans);
                }
            }
        }
        Expression::ObjectExpression(object) => {
            for prop in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(prop) = prop {
                    if let Expression::ArrayExpression(_) = unwrap_ts_wrappers(&prop.value) {
                        collect_expr_spans(&prop.value, scoping, spans);
                    }
                }
            }
        }
        _ => collect_valid_values_span(expr, scoping, spans),
    }
}

fn collect_valid_values_span(expr: &Expression<'_>, scoping: &Scoping, spans: &mut HashSet<u32>) {
    if !matches!(
        parse_object_values_flat(expr, scoping),
        Some(ObjectValuesCall::Valid(_))
    ) {
        return;
    }
    let Expression::CallExpression(flat_call) = unwrap_ts_wrappers(expr) else {
        return;
    };
    let Expression::StaticMemberExpression(flat_member) = unwrap_ts_wrappers(&flat_call.callee)
    else {
        return;
    };
    let Expression::CallExpression(values_call) = unwrap_ts_wrappers(&flat_member.object) else {
        return;
    };
    spans.insert(values_call.span.start);
    if let Some(target) = values_call
        .arguments
        .first()
        .and_then(|a| a.as_expression())
    {
        if let Expression::ObjectExpression(_) = unwrap_ts_wrappers(target) {
            collect_expr_spans(target, scoping, spans);
        }
    }
}
