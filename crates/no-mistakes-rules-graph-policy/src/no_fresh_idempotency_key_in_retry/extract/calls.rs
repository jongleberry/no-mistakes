//! Call expression walking and header/Object.assign sink recording.

use super::super::facts::{ArgFact, CallFact, EscapeFact, FnId, KeyWrite, KeyWriteKind, Target};
use super::body::ExtractCtx;
use super::callee::{resolve_target, static_member_name, unwrap_expr};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

const IMMEDIATE_METHODS: &[&str] = &[
    "then", "catch", "finally", "map", "forEach", "flatMap", "reduce",
];

impl ExtractCtx<'_, '_> {
    pub(super) fn walk_call(
        &mut self,
        fn_id: FnId,
        call: &CallExpression<'_>,
        _enclosing_sink: Option<&str>,
    ) {
        let callee_expr = unwrap_expr(&call.callee);
        if let Some(cb) = match callee_expr {
            Expression::ArrowFunctionExpression(arrow) => {
                Some(self.extract_arrow(fn_id, arrow, None))
            }
            Expression::FunctionExpression(func) => Some(self.extract_fn_expr(fn_id, func, None)),
            _ => None,
        } {
            self.facts.functions[fn_id].calls.push(CallFact {
                callee: Target::Global("<iife>".into()),
                args: Vec::new(),
                line: call.span.start as usize,
                immediate_callbacks: vec![cb],
            });
            return;
        }
        let target = resolve_target(callee_expr, self.facts, self.scoping, self.local_aliases);
        self.record_header_or_assign_call(fn_id, callee_expr, call);
        let is_immediate = callee_expr
            .as_member_expression()
            .and_then(static_member_name)
            .is_some_and(|name| IMMEDIATE_METHODS.contains(&name.as_str()));
        let call_sink = callee_expr
            .as_member_expression()
            .and_then(static_member_name)
            .or_else(|| match callee_expr {
                Expression::Identifier(id) => Some(id.name.to_string()),
                _ => None,
            });
        let mut args = Vec::with_capacity(call.arguments.len());
        let mut immediate_callbacks = Vec::new();
        for arg in &call.arguments {
            let fact = self.arg_fact(fn_id, arg);
            if is_immediate {
                match &fact {
                    ArgFact::Callback(cb) => immediate_callbacks.push(*cb),
                    ArgFact::ConditionalCallbacks(cbs) => {
                        immediate_callbacks.extend(cbs.iter().copied());
                    }
                    _ => {}
                }
            }
            if let Some(inner) = arg.as_expression() {
                if let Expression::ObjectExpression(obj) = unwrap_expr(inner) {
                    self.scan_object_keys(fn_id, obj, call_sink.as_deref(), false);
                } else if !matches!(
                    fact,
                    ArgFact::Callback(_) | ArgFact::ConditionalCallbacks(_)
                ) {
                    if let Some(escape) =
                        resolve_target(inner, self.facts, self.scoping, self.local_aliases)
                    {
                        self.facts.functions[fn_id]
                            .producer_escapes
                            .push(EscapeFact {
                                target: escape,
                                line: inner.span().start as usize,
                            });
                    }
                    self.walk_expr(fn_id, inner, false, false, call_sink.as_deref());
                }
            }
            args.push(fact);
        }
        if let Some(target) = target {
            self.facts.functions[fn_id].calls.push(CallFact {
                callee: target,
                args,
                line: call.span.start as usize,
                immediate_callbacks,
            });
        } else if !immediate_callbacks.is_empty() {
            self.facts.functions[fn_id].calls.push(CallFact {
                callee: Target::Global("<method>".into()),
                args,
                line: call.span.start as usize,
                immediate_callbacks,
            });
        }
    }

    fn record_header_or_assign_call(
        &mut self,
        fn_id: FnId,
        callee_expr: &Expression<'_>,
        call: &CallExpression<'_>,
    ) {
        let Some(member) = callee_expr.as_member_expression() else {
            return;
        };
        let Some(method) = static_member_name(member) else {
            return;
        };
        if matches!(method.as_str(), "set" | "append" | "setHeader") && call.arguments.len() >= 2 {
            if let (Some(key_arg), Some(val_arg)) = (
                call.arguments[0].as_expression(),
                call.arguments[1].as_expression(),
            ) {
                let kind = match unwrap_expr(key_arg) {
                    Expression::StringLiteral(lit) => {
                        KeyWriteKind::Header(no_mistakes_core::ast::js_literal(lit).into_owned())
                    }
                    _ => KeyWriteKind::DynamicHeader,
                };
                let value = self.expr_fact(fn_id, val_arg);
                self.facts.functions[fn_id].key_writes.push(KeyWrite {
                    kind,
                    value,
                    line: call.span.start as usize,
                    sink: Some(method),
                    guarded: false,
                });
            }
        } else if method == "assign"
            && matches!(unwrap_expr(member.object()), Expression::Identifier(id) if id.name == "Object")
        {
            for arg in call.arguments.iter().skip(1) {
                if let Some(Expression::ObjectExpression(obj)) =
                    arg.as_expression().map(unwrap_expr)
                {
                    self.scan_object_keys(fn_id, obj, Some("Object.assign"), false);
                }
            }
        }
    }
}
