use super::{builders_accepted, classify, site_hole, RecoveredSql, ScopeVisitor};
use crate::embedded::helpers::split::compose;
use oxc_ast::ast::CallExpression;

/// The SQL a call to imported helper `name` contributes: a hole, preceded by
/// the builder's own text when the helper receives one.
pub(in crate::embedded::walk) fn recover_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
) -> Option<RecoveredSql> {
    if call.optional
        || !visitor.is_hole_helper(name)
        || super::super::closed_values::closed_call(visitor, call)
    {
        return None;
    }
    let (args, builder) = classify(visitor, call)?;
    builders_accepted(visitor, name, &args)?;
    let hole = site_hole(visitor, call, name, args, true);
    let Some(argument) = builder else {
        return Some(hole);
    };
    let (sql, positions, origin) = visitor.functions.argument_base(argument, call, visitor)?;
    let origins = if visitor.exact_sql_origins {
        super::super::resolve::exact_origins::matching_origins(visitor, argument, &sql)
            .or_else(|| visitor.authored_builder_origins(argument, &sql))
    } else {
        None
    };
    let base = RecoveredSql {
        invocations: Default::default(),
        origins: origins.unwrap_or_else(|| vec![call.span.start; sql.len()]),
        sql,
        line: origin,
        positions,
    };
    compose([base, hole])
}
