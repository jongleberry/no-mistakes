use super::super::facts::{ExprFact, FnId, Target};
use super::body::ExtractCtx;
use super::callee::{resolve_target, static_member_name, unwrap_expr};
use oxc_ast::ast::{Argument, CallExpression, Expression, TaggedTemplateExpression};

const STRING_TRANSFORMS: &[&str] = &[
    "replace",
    "replaceAll",
    "slice",
    "substring",
    "substr",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "trimStart",
    "trimEnd",
    "concat",
    "padStart",
    "padEnd",
    "toString",
];

const CALLBACK_VALUE_METHODS: &[&str] =
    &["reduce", "reduceRight", "map", "flatMap", "then", "catch"];

impl ExtractCtx<'_, '_> {
    pub(super) fn call_expr_fact(&mut self, fn_id: FnId, call: &CallExpression<'_>) -> ExprFact {
        if let Some(member) = unwrap_expr(&call.callee).as_member_expression() {
            if let Some(method) = static_member_name(member) {
                if STRING_TRANSFORMS.contains(&method.as_str()) {
                    let mut parts = vec![self.expr_fact(fn_id, member.object())];
                    if method == "concat" {
                        parts.extend(
                            call.arguments
                                .iter()
                                .filter_map(Argument::as_expression)
                                .map(|expr| self.expr_fact(fn_id, expr)),
                        );
                    }
                    if matches!(
                        method.as_str(),
                        "slice" | "substring" | "substr" | "replace" | "replaceAll"
                    ) {
                        return ExprFact::Conditional(vec![
                            ExprFact::Derived(parts),
                            ExprFact::Unknown,
                        ]);
                    }
                    return ExprFact::Derived(parts);
                }
            }
        }
        if let Expression::Identifier(id) = unwrap_expr(&call.callee) {
            if self
                .scoping
                .get_reference(id.reference_id())
                .symbol_id()
                .is_none()
                && id.name == "String"
            {
                let args = call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .into_iter()
                    .map(|expr| self.expr_fact(fn_id, expr))
                    .collect();
                return ExprFact::Derived(args);
            }
        }
        let target = self.call_target(fn_id, &call.callee);
        let callback_method = unwrap_expr(&call.callee)
            .as_member_expression()
            .and_then(static_member_name)
            .filter(|name| CALLBACK_VALUE_METHODS.contains(&name.as_str()));
        let mut args = Vec::new();
        let mut spread = None;
        for (idx, arg) in call.arguments.iter().enumerate() {
            if let Some(expr) = arg.as_expression() {
                let is_cb = callback_method.is_some()
                    && (idx == 0 || (idx == 1 && callback_method.as_deref() == Some("then")));
                if let Some(cb_target) = is_cb
                    .then(|| {
                        let is_undef = matches!(
                            unwrap_expr(expr),
                            Expression::Identifier(id)
                                if id.name == "undefined"
                                    && self
                                        .scoping
                                        .get_reference(id.reference_id())
                                        .symbol_id()
                                        .is_none()
                        );
                        (!is_undef).then(|| self.call_target(fn_id, expr)).flatten()
                    })
                    .flatten()
                {
                    args.push(ExprFact::CallbackArg {
                        callee: cb_target,
                        value: Box::new(self.expr_fact(fn_id, expr)),
                        line: call.span.start as usize,
                    });
                } else {
                    args.push(self.expr_fact(fn_id, expr));
                }
            } else {
                spread.get_or_insert(args.len());
                if let Argument::SpreadElement(item) = arg {
                    args.push(self.expr_fact(fn_id, &item.argument));
                }
            }
        }
        let Some(target) = target else {
            args.push(self.expr_fact(fn_id, &call.callee));
            return ExprFact::Opaque(args);
        };
        ExprFact::Call {
            callee: target,
            args,
            spread,
            line: call.span.start as usize,
        }
    }

    pub(super) fn call_target(&mut self, fn_id: FnId, callee: &Expression<'_>) -> Option<Target> {
        match unwrap_expr(callee) {
            Expression::ArrowFunctionExpression(arrow) => {
                Some(Target::Immediate(self.extract_arrow(fn_id, arrow, None)))
            }
            Expression::FunctionExpression(func) => {
                Some(Target::Immediate(self.extract_fn_expr(fn_id, func, None)))
            }
            other => resolve_target(other, self.facts, self.scoping, self.local_aliases),
        }
    }

    pub(super) fn tagged_template_fact(
        &mut self,
        fn_id: FnId,
        tagged: &TaggedTemplateExpression<'_>,
    ) -> ExprFact {
        let mut args = Vec::with_capacity(tagged.quasi.expressions.len() + 1);
        args.push(ExprFact::Defined);
        args.extend(
            tagged
                .quasi
                .expressions
                .iter()
                .map(|part| self.expr_fact(fn_id, part)),
        );
        let Some(target) = self.call_target(fn_id, &tagged.tag) else {
            args.push(self.expr_fact(fn_id, &tagged.tag));
            return ExprFact::Opaque(args);
        };
        ExprFact::Call {
            callee: target,
            args,
            spread: None,
            line: tagged.span.start as usize,
        }
    }
}
