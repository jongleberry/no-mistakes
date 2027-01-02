//! Call expression and header sink recording.

use super::super::facts::{
    ArgFact, CallFact, EscapeFact, ExprFact, FnId, KeyWrite, KeyWriteKind, Target,
};
use super::body::ExtractCtx;
use super::callee::{
    ident_symbol, is_unbound_arguments, resolve_target, static_member_name, unwrap_expr,
};
use oxc_ast::ast::{CallExpression, Expression, TaggedTemplateExpression};
use oxc_span::GetSpan;

const IMMEDIATE_METHODS: &[&str] = &[
    "then", "catch", "finally", "map", "forEach", "flatMap", "reduce",
];

impl ExtractCtx<'_, '_> {
    pub(super) fn mark_mutated_expr(&mut self, expr: &Expression<'_>) {
        if let Some(sym) = ident_symbol(self.scoping, expr) {
            self.facts.mutated_params.insert(sym);
        } else if is_unbound_arguments(self.scoping, expr) {
            self.facts.functions[self.frame.id].mutated_arguments = true;
        }
    }

    pub(super) fn record_call(&mut self, fn_id: FnId, call: &CallExpression<'_>) -> Option<String> {
        let callee_expr = unwrap_expr(&call.callee);
        if let Some(member) = callee_expr.as_member_expression() {
            self.mark_mutated_expr(member.object());
        }
        let immediate = match callee_expr {
            Expression::ArrowFunctionExpression(arrow) => {
                Some(self.extract_arrow(fn_id, arrow, None))
            }
            Expression::FunctionExpression(func) => Some(self.extract_fn_expr(fn_id, func, None)),
            _ => None,
        };
        let target = resolve_target(callee_expr, self.facts, self.scoping, self.local_aliases);
        let target = immediate.map(Target::Immediate).or(target);
        self.record_header_call(fn_id, callee_expr, call);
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
                    ArgFact::Callback(cb) => immediate_callbacks.push(Target::Immediate(*cb)),
                    ArgFact::Expr(ExprFact::Binding {
                        symbol, prop: None, ..
                    }) => {
                        immediate_callbacks.push(Target::Local(*symbol));
                    }
                    ArgFact::Expr(ExprFact::TargetRef(target)) => {
                        immediate_callbacks.push(target.clone());
                    }
                    ArgFact::ConditionalCallbacks(cbs) => {
                        immediate_callbacks.extend(cbs.iter().copied().map(Target::Immediate));
                    }
                    _ => {}
                }
            }
            if let Some(inner) = arg.as_expression() {
                self.mark_mutated_expr(inner);
                if !matches!(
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
                }
            }
            args.push(fact);
        }
        let target = target.or_else(|| {
            (!immediate_callbacks.is_empty()).then(|| Target::Global("<method>".into()))
        });
        if let Some(callee) = target {
            self.facts.functions[fn_id].calls.push(CallFact {
                callee,
                args,
                line: call.span.start as usize,
                conditional: self.frame.is_conditional(),
                offset: call.span.end,
                immediate_callbacks,
            });
        }
        call_sink
    }

    pub(super) fn record_tagged_template(
        &mut self,
        fn_id: FnId,
        tagged: &TaggedTemplateExpression<'_>,
    ) {
        let mut args = Vec::with_capacity(tagged.quasi.expressions.len() + 1);
        args.push(ArgFact::Expr(ExprFact::Defined));
        for expr in &tagged.quasi.expressions {
            self.mark_mutated_expr(expr);
            if let Some(escape) = resolve_target(expr, self.facts, self.scoping, self.local_aliases)
            {
                self.facts.functions[fn_id]
                    .producer_escapes
                    .push(EscapeFact {
                        target: escape,
                        line: expr.span().start as usize,
                    });
            }
            args.push(ArgFact::Expr(self.expr_fact(fn_id, expr)));
        }
        if let Some(callee) = self.call_target(fn_id, &tagged.tag) {
            self.facts.functions[fn_id].calls.push(CallFact {
                callee,
                args,
                line: tagged.span.start as usize,
                conditional: self.frame.is_conditional(),
                offset: tagged.span.end,
                immediate_callbacks: Vec::new(),
            });
        }
    }

    fn record_header_call(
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
        if !self.header_method(member.object(), &method) {
            return;
        }
        if call
            .arguments
            .iter()
            .take(2)
            .any(|arg| arg.as_expression().is_none())
        {
            self.opaque_headers(fn_id, call.span.start as usize);
            return;
        }
        if call.arguments.len() >= 2 {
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
                    offset: call.span.start,
                    kind,
                    value,
                    line: call.span.start as usize,
                    sink: Some(method),
                    member: None,
                    lazy: false,
                    uncertain: self.frame.is_conditional(),
                });
            }
        }
    }
}
