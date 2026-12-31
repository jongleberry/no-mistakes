use super::{resolve_const, support::static_key_name, ServerRouteVisitor, MAX_CONST_DEPTH};
use oxc_ast::ast::{Expression, Function, ObjectExpression, ObjectPropertyKind};
use std::collections::HashMap;

impl ServerRouteVisitor<'_> {
    pub(super) fn method_params(&self, method: &Function<'_>) -> Vec<String> {
        let Some(body) = &method.body else {
            return Vec::new();
        };
        self.query_params_from_function(
            &method.params,
            &body.statements,
            &self.named_handler_query_params,
        )
        .into_iter()
        .collect()
    }

    pub(super) fn handler_params<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
        depth: usize,
    ) -> Vec<String> {
        let value = resolve_const(expr, consts);
        let Expression::ObjectExpression(object) = value else {
            return self.query_params_from_handler(value);
        };
        self.object_handler_params(object, consts, depth)
            .unwrap_or_default()
    }

    fn object_handler_params<'a>(
        &mut self,
        object: &'a ObjectExpression<'a>,
        consts: &HashMap<&'a str, &'a Expression<'a>>,
        depth: usize,
    ) -> Option<Vec<String>> {
        // Only the handler defines the contract. Middleware may read unrelated keys.
        object
            .properties
            .iter()
            .rev()
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(entry)
                    if static_key_name(&entry.key, consts).as_deref() == Some("handler") =>
                {
                    Some(self.query_params_from_handler(resolve_const(&entry.value, consts)))
                }
                ObjectPropertyKind::MethodProperty(method)
                    if static_key_name(&method.key, consts).as_deref() == Some("handler") =>
                {
                    Some(self.method_params(&method.value))
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if depth < MAX_CONST_DEPTH {
                        if let Expression::ObjectExpression(inner) =
                            resolve_const(&spread.argument, consts)
                        {
                            return self.object_handler_params(inner, consts, depth + 1);
                        }
                    }
                    self.warn(spread.span.start, "Unanalyzable TanStack Start handler spread. Put handler after the spread or spread a same-file const object.");
                    // The spread may replace an earlier handler.
                    Some(Vec::new())
                }
                _ => None,
            })
    }
}
