use super::{builders_accepted, classify, site_hole, RecoveredSql, ScopeVisitor};
use crate::embedded::helpers::split::compose;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

/// The SQL a call to imported helper `name` contributes: a hole, preceded by
/// the builder's own text when the helper receives one.
pub(in crate::embedded::walk) fn recover_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
) -> Option<RecoveredSql> {
    if !visitor.is_hole_helper(name) {
        return None;
    }
    run_call(visitor, call, name)
}

/// [`recover_call`] without the test that running the helper is needed: one with
/// a fixed text is run for a call that gives it a fragment.
pub(in crate::embedded::walk) fn run_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
) -> Option<RecoveredSql> {
    if call.optional || super::super::closed_values::closed_call(visitor, call) {
        return None;
    }
    let (args, builder) = classify(visitor, call).or_else(|| {
        visitor.functions.has_static_helper(name).then_some(())?;
        Some((super::args::fixed::binds(visitor, call)?, None))
    })?;
    builders_accepted(visitor, name, &args)?;
    // The projection replaces the literal base when a helper copies it.
    // Reuse the exact text and positions already recovered for this argument.
    if let (Some(Expression::CallExpression(_)), [super::SiteArg::Fragment(fragment)]) =
        (builder.map(unwrap_ts_wrappers), args.as_slice())
    {
        let base = *fragment.0.clone();
        return compose([base, site_hole(visitor, call, name, args, true)]);
    }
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
