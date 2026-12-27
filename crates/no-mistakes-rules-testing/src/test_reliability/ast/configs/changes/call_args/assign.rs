use super::super::super::super::Collector;
use super::super::super::exports::Export;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use oxc_syntax::operator::LogicalOperator;

pub(super) fn is_plain_object_literal_obj(obj: &ObjectExpression<'_>) -> bool {
    obj.properties.iter().all(|entry| {
        matches!(
            entry,
            ObjectPropertyKind::ObjectProperty(prop)
                if property_key_name(&prop.key).is_some_and(|k| k != "__proto__")
        )
    })
}

pub(super) fn is_plain_object_literal(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::ObjectExpression(obj) if is_plain_object_literal_obj(obj)
    )
}

impl<'ast> Collector<'_, 'ast> {
    fn is_plain_object_literal_counted(&self, obj: &ObjectExpression<'_>) -> bool {
        obj.properties.iter().all(|entry| {
            self.read_constants
                .fn_cache
                .record_assign_source_prop_visit();
            matches!(
                entry,
                ObjectPropertyKind::ObjectProperty(prop)
                    if property_key_name(&prop.key).is_some_and(|k| k != "__proto__")
            )
        })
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
                        Expression::ObjectExpression(obj) => {
                            self.is_plain_object_literal_counted(obj)
                        }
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
                        if is_plain_object_literal(self.resolve_const(rhs))
                )
            })
    }

    fn is_plain_assign_source(&self, expr: &Expression<'ast>) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => self.is_plain_object_literal_counted(obj),
            Expression::Identifier(id) => self
                .bindings
                .symbol(id)
                .is_some_and(|sym| self.is_plain_object_symbol(sym)),
            Expression::StaticMemberExpression(member)
                if member.property.name == "exports"
                    && matches!(
                        unwrap_ts_wrappers(&member.object),
                        Expression::Identifier(id)
                            if id.name == "module" && self.bindings.symbol(id).is_none()
                    ) =>
            {
                self.is_plain_cjs_exports()
            }
            _ => false,
        }
    }

    pub(super) fn is_safe_object_spread(&self, expr: &Expression<'ast>) -> bool {
        if self.is_definitely_primitive(expr) {
            return true;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => self.is_plain_object_literal_counted(obj),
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
            Expression::StaticMemberExpression(member)
                if member.property.name == "exports"
                    && matches!(
                        unwrap_ts_wrappers(&member.object),
                        Expression::Identifier(id)
                            if id.name == "module" && self.bindings.symbol(id).is_none()
                    ) =>
            {
                self.is_plain_cjs_exports()
            }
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

    pub(super) fn is_object_passthrough(
        &self,
        call: &'ast CallExpression<'ast>,
        arg_index: usize,
    ) -> bool {
        let Some(("Object", name)) = self.unbound_object_method(&call.callee) else {
            return false;
        };
        (name == "freeze" && arg_index == 0)
            || (name == "assign"
                && arg_index > 0
                && call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .is_some_and(is_plain_object_literal)
                && call.arguments.iter().skip(1).all(|a| {
                    a.as_expression()
                        .is_some_and(|e| self.is_plain_assign_source(e))
                }))
    }
}
