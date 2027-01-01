//! Helper methods for JSX guard props, action callbacks, and component targets.

use super::super::super::facts::{ActionCall, RowKey, Target, ValueSource};
use super::super::expr::{eq_operands, extract_row_key, resolve_source, symbol_of, unwrap_expr};
use super::super::handler::analyze_handler;
use super::JsxWalker;
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, Expression, JSXElementName, JSXMemberExpressionObject,
    Statement, UnaryOperator,
};

pub(super) fn is_guard_prop(name: &str) -> bool {
    matches!(name, "disabled" | "aria-disabled")
}

pub(super) fn is_action_prop(name: &str) -> bool {
    matches!(
        name,
        "onClick" | "onPress" | "onAction" | "onConfirm" | "onSubmit"
    )
}

impl JsxWalker<'_> {
    pub(super) fn absent_action(&self, expr: &Expression<'_>) -> bool {
        match unwrap_expr(expr) {
            Expression::NullLiteral(_) => true,
            Expression::Identifier(id) => {
                id.name == "undefined" && symbol_of(expr, self.scoping).is_none()
            }
            _ => false,
        }
    }

    pub(super) fn extract_eq_row(&self, expr: &Expression<'_>) -> Option<(ValueSource, RowKey)> {
        let expr = unwrap_expr(expr);
        if let Some(sym) = symbol_of(expr, self.scoping) {
            if let Some(found) = self.row_eq_aliases.get(&sym) {
                return Some(found.clone());
            }
        }
        if let Some((l, r, true)) = eq_operands(expr) {
            if let Some(src) = resolve_source(l, self.scope, self.scoping) {
                if let Some(key) = extract_row_key(r, self.scoping) {
                    return Some((src, key));
                }
            }
            if let Some(src) = resolve_source(r, self.scope, self.scoping) {
                if let Some(key) = extract_row_key(l, self.scoping) {
                    return Some((src, key));
                }
            }
        }
        if let Expression::LogicalExpression(log) = expr {
            return self
                .extract_eq_row(&log.left)
                .or_else(|| self.extract_eq_row(&log.right));
        }
        None
    }

    pub(super) fn extract_action(&mut self, expr: &Expression<'_>) -> Option<ActionCall> {
        match unwrap_expr(expr) {
            Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
                let src = resolve_source(expr, self.scope, self.scoping)?;
                Some(ActionCall::Ref {
                    source: src,
                    args: Vec::new(),
                })
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let single_expr = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => match body.statements.as_slice() {
                        [Statement::ExpressionStatement(es)] => Some(&es.expression),
                        _ => None,
                    },
                    body => body.as_expression(),
                };
                if let Some(call) = single_expr.and_then(unwrap_call) {
                    if let Some(src) = resolve_source(&call.callee, self.scope, self.scoping) {
                        let args = call
                            .arguments
                            .iter()
                            .map(|a| {
                                a.as_expression()
                                    .and_then(|e| extract_row_key(e, self.scoping))
                            })
                            .collect();
                        return Some(ActionCall::Ref { source: src, args });
                    }
                }
                if let ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                    let handler = analyze_handler(
                        &arrow.params.items,
                        &body.statements,
                        arrow.span.start as usize,
                        self.scope,
                        self.scoping,
                        self.file_facts,
                        self.unit,
                    );
                    return Some(inline_action(handler, &body.statements));
                }
                None
            }
            Expression::FunctionExpression(func) => {
                let stmts = func.body.as_ref()?.statements.as_slice();
                let handler = analyze_handler(
                    &func.params.items,
                    stmts,
                    func.span.start as usize,
                    self.scope,
                    self.scoping,
                    self.file_facts,
                    self.unit,
                );
                Some(inline_action(handler, stmts))
            }
            _ => None,
        }
    }

    pub(super) fn opening_target(&self, name: &JSXElementName<'_>) -> Option<Target> {
        match name {
            JSXElementName::IdentifierReference(id) => {
                super::super::module::module_binding(id, self.scoping)?;
                let name = id.name.as_str();
                Some(match self.file_facts.imports.get(name) {
                    Some((spec, imported)) => Target::Import(spec.clone(), imported.clone()),
                    None => Target::Local(name.to_owned()),
                })
            }
            JSXElementName::MemberExpression(m) => {
                let JSXMemberExpressionObject::IdentifierReference(obj) = &m.object else {
                    return None;
                };
                super::super::module::module_binding(obj, self.scoping)?;
                let (spec, imported) = self.file_facts.imports.get(obj.name.as_str())?;
                let prop = m.property.name.to_string();
                Some(if imported == "*" {
                    Target::Import(spec.clone(), prop)
                } else {
                    Target::Member(spec.clone(), imported.clone(), prop)
                })
            }
            _ => None,
        }
    }
}

fn unwrap_call<'a>(expr: &'a Expression<'a>) -> Option<&'a CallExpression<'a>> {
    match unwrap_expr(expr) {
        Expression::CallExpression(c) => Some(c),
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::Void => {
            unwrap_call(&u.argument)
        }
        _ => None,
    }
}

pub(super) fn map_binding(call: &CallExpression<'_>) -> Option<String> {
    let params = match unwrap_expr(call.arguments.first()?.as_expression()?) {
        Expression::ArrowFunctionExpression(a) => &a.params,
        Expression::FunctionExpression(f) => &f.params,
        _ => return None,
    };
    let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &params.items.first()?.pattern else {
        return None;
    };
    Some(format!("sym:{}", id.symbol_id().index()))
}

fn inline_action(
    handler: super::super::super::facts::HandlerFact,
    stmts: &[Statement<'_>],
) -> ActionCall {
    // Empty handlers are known no-ops. A statement delegating the action is
    // opaque unless we could trace the call or analyze the state update inline.
    if handler.sets.is_empty()
        && handler.clear_by_state.is_empty()
        && stmts.iter().any(|stmt| {
            let expr = match stmt {
                Statement::ExpressionStatement(e) => Some(&e.expression),
                Statement::ReturnStatement(r) => r.argument.as_ref(),
                _ => None,
            };
            expr.is_some_and(|e| unwrap_call(e).is_some())
        })
    {
        ActionCall::Unknown
    } else {
        ActionCall::Inline { handler }
    }
}
