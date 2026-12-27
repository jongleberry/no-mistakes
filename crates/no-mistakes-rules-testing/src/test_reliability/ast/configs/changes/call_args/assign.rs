use super::super::super::super::Collector;
use super::super::super::exports::Export;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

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
    fn is_plain_assign_source(&self, expr: &Expression<'ast>) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => is_plain_object_literal_obj(obj),
            Expression::Identifier(id) => self
                .bindings
                .symbol(id)
                .and_then(|s| self.bindings.any_var_initializer(s))
                .is_some_and(is_plain_object_literal),
            Expression::StaticMemberExpression(member)
                if member.property.name == "exports"
                    && matches!(
                        unwrap_ts_wrappers(&member.object),
                        Expression::Identifier(id)
                            if id.name == "module" && self.bindings.symbol(id).is_none()
                    ) =>
            {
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
