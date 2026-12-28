use super::super::super::super::Collector;
use super::super::super::exports::Export;
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression};
use oxc_semantic::SymbolId;
use oxc_syntax::operator::LogicalOperator;

impl<'ast> Collector<'_, 'ast> {
    fn is_plain_object_literal_obj(&self, obj: &ObjectExpression<'_>) -> bool {
        self.read_constants
            .fn_cache
            .object_expr_safety(obj)
            .plain_literal
    }

    fn is_plain_object_literal(&self, expr: &Expression<'_>) -> bool {
        matches!(
            unwrap_ts_wrappers(expr),
            Expression::ObjectExpression(obj) if self.is_plain_object_literal_obj(obj)
        )
    }

    fn is_module_exports_member(&self, expr: &Expression<'ast>) -> bool {
        matches!(
            unwrap_ts_wrappers(expr),
            Expression::StaticMemberExpression(member)
                if member.property.name == "exports"
                    && matches!(
                        unwrap_ts_wrappers(&member.object),
                        Expression::Identifier(id)
                            if id.name == "module" && self.bindings.symbol(id).is_none()
                    )
        )
    }

    pub(super) fn is_plain_object_symbol(&self, sym: SymbolId) -> bool {
        self.read_constants
            .fn_cache
            .cached_plain_object_symbol(sym, || {
                self.bindings
                    .any_var_initializer(sym)
                    .is_some_and(|init| match unwrap_ts_wrappers(init) {
                        Expression::ObjectExpression(obj) => self.is_plain_object_literal_obj(obj),
                        other => {
                            self.is_module_exports_member(other) && self.is_plain_cjs_exports()
                        }
                    })
            })
    }

    fn is_plain_cjs_exports(&self) -> bool {
        *self
            .read_constants
            .fn_cache
            .plain_cjs_exports
            .get_or_init(|| {
                matches!(
                    self.config_export(self.bindings.program),
                    Some(Export::CommonJs(_, rhs))
                        if self.is_plain_object_literal(self.resolve_const(rhs))
                )
            })
    }

    fn is_plain_assign_source(&self, expr: &Expression<'ast>) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => self.is_plain_object_literal_obj(obj),
            Expression::Identifier(id) => self
                .bindings
                .symbol(id)
                .is_some_and(|sym| self.is_plain_object_symbol(sym)),
            other if self.is_module_exports_member(other) => self.is_plain_cjs_exports(),
            _ => false,
        }
    }

    pub(super) fn is_safe_object_spread(&self, expr: &'ast Expression<'ast>) -> bool {
        if self.is_definitely_primitive(expr) {
            return true;
        }
        // A spread copies data properties, even when they came from another
        // spread. Keep rejecting accessors and custom prototypes.
        let source = self.literal_member_value(expr).unwrap_or(expr);
        if matches!(source, Expression::ArrayExpression(_)) {
            return true;
        }
        if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(self.resolve_const(source)) {
            return self
                .read_constants
                .fn_cache
                .object_expr_safety(obj)
                .safe_wrapper;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => self.bindings.symbol(id).is_some_and(|sym| {
                match self.bindings.any_var_initializer(sym) {
                    Some(init) => {
                        self.is_definitely_primitive(init) || self.is_plain_object_symbol(sym)
                    }
                    None => true,
                }
            }),
            Expression::ConditionalExpression(c) => {
                self.is_safe_object_spread(&c.consequent)
                    && self.is_safe_object_spread(&c.alternate)
            }
            Expression::LogicalExpression(l) => match l.operator {
                LogicalOperator::And => self.is_safe_object_spread(&l.right),
                LogicalOperator::Or | LogicalOperator::Coalesce => {
                    self.is_safe_object_spread(&l.left) && self.is_safe_object_spread(&l.right)
                }
            },
            other if self.is_module_exports_member(other) => self.is_plain_cjs_exports(),
            other if other.as_member_expression().is_some() => {
                let mut root = other;
                while let Some(member) = root.as_member_expression() {
                    root = unwrap_ts_wrappers(member.object());
                }
                matches!(
                    root,
                    Expression::Identifier(id)
                        if self.bindings.symbol(id).is_some_and(|sym| {
                            self.bindings.any_var_initializer(sym).is_none()
                        })
                )
            }
            _ => false,
        }
    }

    pub(in super::super::super) fn is_plain_write_target_expr(
        &self,
        expr: &'ast Expression<'ast>,
        path: &MemberPath<'ast>,
    ) -> bool {
        let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(self.resolve_const(expr)) else {
            return false;
        };
        if !self.is_plain_object_literal_obj(obj) {
            return false;
        }
        if path.depth() <= 1 {
            return true;
        }
        if path.depth() > 2 {
            return false;
        }
        path.first_property()
            .and_then(|root| {
                self.read_constants
                    .fn_cache
                    .lookup_entry_property(&obj.properties, root)
            })
            .and_then(|prop| prop.value)
            .is_some_and(|v| self.is_plain_object_literal(self.resolve_const(v)))
    }

    pub(in super::super::super) fn is_plain_write_target_symbol(
        &self,
        sym: SymbolId,
        path: &MemberPath<'ast>,
    ) -> bool {
        self.bindings
            .any_var_initializer(sym)
            .is_some_and(|init| self.is_plain_write_target_expr(init, path))
    }

    pub(super) fn is_object_passthrough(
        &self,
        call: &'ast CallExpression<'ast>,
        arg_index: usize,
    ) -> bool {
        let Some(("Object", name)) = self.unbound_object_method(&call.callee) else {
            return false;
        };
        if name == "freeze" && arg_index == 0 {
            return true;
        }
        if name != "assign" || arg_index == 0 {
            return false;
        }
        self.read_constants.fn_cache.cached_object_assign_call(
            std::ptr::from_ref(call).addr(),
            || {
                call.arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .is_some_and(|e| self.is_plain_object_literal(e))
                    && call.arguments.iter().skip(1).all(|a| {
                        self.read_constants.fn_cache.record_assign_call_arg_visit();
                        a.as_expression()
                            .is_some_and(|e| self.is_plain_assign_source(e))
                    })
            },
        )
    }
}
