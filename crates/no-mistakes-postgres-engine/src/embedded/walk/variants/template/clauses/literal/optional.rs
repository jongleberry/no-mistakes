//! Recovers a domain-independent optional or constant SQL clause hole for
//! combination with closed-domain identifiers (`template::identifiers`).
use super::super::super::super::super::ScopeVisitor;
use super::super::super::super::{Recovered, ValueKind};
use super::{conditional, constant, plain};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

pub(in crate::embedded::walk::variants::template) fn recover_optional_hole(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
) -> Option<Vec<Recovered>> {
    if visitor.head_calls_only || visitor.expr_references_domain(expr) {
        return None;
    }
    let [constraints] = visitor.variant_paths.as_slice() else {
        return None;
    };
    let unwrapped = unwrap_ts_wrappers(expr);
    let values = match unwrapped {
        Expression::Identifier(_) => constant(visitor, unwrapped, constraints)?,
        Expression::ConditionalExpression(branch) => {
            conditional(visitor, branch, 8, constraints)?
        }
        _ => return None,
    };
    let valid = !values.is_empty()
        && plain(&values)
        && values.iter().all(|value| {
            value.value == ValueKind::Sql
                && !value.variants_truncated
                && !value.closed_domain
                && !value.sql.contains('\0')
                && !crate::embedded::helpers::sentinel::contains(&value.sql)
        });
    valid.then_some(values)
}
