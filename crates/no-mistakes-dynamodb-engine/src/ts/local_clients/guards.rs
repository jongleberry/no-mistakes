use super::ir::{expr_key_repr, ClassCtx};
use super::{
    is_absence_literal, is_global_id, is_global_undefined, is_sdk_client_class,
    unwrap_keep_non_null,
};
use crate::ts::imports::TsDynamoImports;
use crate::ts::visit::TsCollector;
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, ConditionalExpression, Expression, LogicalExpression,
    LogicalOperator, UnaryOperator,
};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(in crate::ts) struct ClientGuard {
    pub(in crate::ts) defined_when_true: Vec<String>,
    pub(in crate::ts) defined_when_false: Vec<String>,
}

impl ClientGuard {
    fn from_true(name: String) -> Self {
        Self {
            defined_when_true: vec![name],
            defined_when_false: Vec::new(),
        }
    }

    fn from_false(name: String) -> Self {
        Self {
            defined_when_true: Vec::new(),
            defined_when_false: vec![name],
        }
    }

    fn negate(self) -> Self {
        Self {
            defined_when_true: self.defined_when_false,
            defined_when_false: self.defined_when_true,
        }
    }
}

fn union(mut a: Vec<String>, b: Vec<String>) -> Vec<String> {
    for name in b {
        if !a.contains(&name) {
            a.push(name);
        }
    }
    a
}

fn intersect(a: Vec<String>, b: &[String]) -> Vec<String> {
    a.into_iter().filter(|name| b.contains(name)).collect()
}

pub(in crate::ts) fn extract_client_guard_in_class(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> ClientGuard {
    match unwrap_keep_non_null(expr) {
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            extract_client_guard_in_class(&u.argument, imports, bindings, class_ctx).negate()
        }
        Expression::LogicalExpression(log) => {
            let l = extract_client_guard_in_class(&log.left, imports, bindings, class_ctx);
            let r = extract_client_guard_in_class(&log.right, imports, bindings, class_ctx);
            match log.operator {
                LogicalOperator::And => ClientGuard {
                    defined_when_true: union(l.defined_when_true, r.defined_when_true),
                    defined_when_false: intersect(l.defined_when_false, &r.defined_when_false),
                },
                LogicalOperator::Or => ClientGuard {
                    defined_when_true: intersect(l.defined_when_true, &r.defined_when_true),
                    defined_when_false: union(l.defined_when_false, r.defined_when_false),
                },
                LogicalOperator::Coalesce => ClientGuard::default(),
            }
        }
        Expression::BinaryExpression(bin) => {
            extract_binary_guard(bin, imports, bindings, class_ctx)
        }
        Expression::CallExpression(call)
            if call.arguments.len() == 1
                && matches!(unwrap_keep_non_null(&call.callee), Expression::Identifier(id)
                    if id.name == "Boolean" && is_global_id(id, bindings)) =>
        {
            call.arguments
                .first()
                .and_then(|a| a.as_expression())
                .and_then(|e| expr_guard_key(e, bindings, class_ctx))
                .map_or_else(ClientGuard::default, ClientGuard::from_true)
        }
        other => expr_guard_key(other, bindings, class_ctx)
            .map_or_else(ClientGuard::default, ClientGuard::from_true),
    }
}

fn extract_binary_guard(
    bin: &BinaryExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    class_ctx: ClassCtx,
) -> ClientGuard {
    if bin.operator == BinaryOperator::Instanceof
        && is_sdk_client_class(&bin.right, imports, bindings)
    {
        return expr_guard_key(&bin.left, bindings, class_ctx)
            .map_or_else(ClientGuard::default, ClientGuard::from_true);
    }
    if let Some(g) = typeof_guard(bin) {
        return g;
    }
    let (target, is_eq) = match bin.operator {
        BinaryOperator::StrictInequality => (
            pair_target(&bin.left, &bin.right, bindings, false, class_ctx),
            false,
        ),
        BinaryOperator::StrictEquality => (
            pair_target(&bin.left, &bin.right, bindings, false, class_ctx),
            true,
        ),
        BinaryOperator::Inequality => (
            pair_target(&bin.left, &bin.right, bindings, true, class_ctx),
            false,
        ),
        BinaryOperator::Equality => (
            pair_target(&bin.left, &bin.right, bindings, true, class_ctx),
            true,
        ),
        _ => return ClientGuard::default(),
    };
    match (target, is_eq) {
        (Some(name), false) => ClientGuard::from_true(name),
        (Some(name), true) => ClientGuard::from_false(name),
        (None, _) => ClientGuard::default(),
    }
}

include!("guards_binary.rs");

impl<'a> TsCollector<'a> {
    pub(in crate::ts) fn walk_logical_expr(&mut self, expr: &LogicalExpression<'a>) {
        self.visit_expression(&expr.left);
        let guard = extract_client_guard_in_class(
            &expr.left,
            &self.imports,
            &self.local_clients.bindings,
            self.current_class,
        );
        let before = self.snapshot_scopes();
        match expr.operator {
            LogicalOperator::And => self.narrow_client_vars(&guard.defined_when_true),
            LogicalOperator::Or => self.narrow_client_vars(&guard.defined_when_false),
            LogicalOperator::Coalesce => {}
        }
        self.visit_expression(&expr.right);
        self.join_snapshot(before);
    }

    pub(in crate::ts) fn walk_conditional_expr(&mut self, expr: &ConditionalExpression<'a>) {
        self.visit_expression(&expr.test);
        let guard = extract_client_guard_in_class(
            &expr.test,
            &self.imports,
            &self.local_clients.bindings,
            self.current_class,
        );
        let before = self.snapshot_scopes();
        self.narrow_client_vars(&guard.defined_when_true);
        self.visit_expression(&expr.consequent);
        let after_then = self.swap_snapshot(before);
        self.narrow_client_vars(&guard.defined_when_false);
        self.visit_expression(&expr.alternate);
        self.join_snapshot(after_then);
    }
}
