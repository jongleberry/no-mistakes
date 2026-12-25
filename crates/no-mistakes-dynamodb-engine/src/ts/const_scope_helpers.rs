pub(super) fn unwrap_call_start(mut expr: &Expression<'_>) -> Option<u32> {
    for _ in 0..8 {
        match expr {
            Expression::AwaitExpression(a) => expr = &a.argument,
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            Expression::ChainExpression(c) => match &c.expression {
                oxc_ast::ast::ChainElement::CallExpression(call) => return Some(call.span.start),
                _ => return None,
            },
            Expression::CallExpression(call) => return Some(call.span.start),
            _ => return None,
        }
    }
    None
}

/// The value a declaration keeps. A write from another function is out of
/// sight here, so an absent start value proves nothing about later reads.
pub(super) fn declared_value(
    clients: &super::local_clients::LocalClientIndex,
    binding: u32,
    value: StaticExpr,
) -> StaticExpr {
    if !clients.is_captured_mutated(binding) {
        return value;
    }
    match value {
        StaticExpr::Undefined => StaticExpr::WrittenElsewhere,
        StaticExpr::Null => StaticExpr::Dynamic,
        value => value,
    }
}

impl TsCollector<'_> {
    pub(super) fn match_paginator_call(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<DynamoOpKind> {
        match &call.callee {
            Expression::Identifier(id) => self.imports.resolve_paginator_name(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(ns) = &m.object else {
                    return None;
                };
                self.imports
                    .namespaces
                    .contains(ns.name.as_str())
                    .then(|| map_paginator_symbol(m.property.name.as_str()))?
            }
            _ => None,
        }
    }
}
