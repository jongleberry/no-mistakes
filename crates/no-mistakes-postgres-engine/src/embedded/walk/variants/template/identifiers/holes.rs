//! What each interpolation of an identifier template is.
use super::super::clauses::recover_optional_hole;
use super::{
    join, parse_branch, piece, resolve_domain_column, unwrap_ts_wrappers, DomainHole, Expression,
    GetSpan, Input, ScopeVisitor, TemplateLiteral,
};

/// Every hole as an input, or the first one that is none.
pub(super) fn classify_holes<'e, 'a>(
    visitor: &ScopeVisitor<'_>,
    template: &'e TemplateLiteral<'a>,
    deferred_failure: &mut Option<String>,
) -> Result<Vec<Input>, &'e Expression<'a>> {
    template
        .expressions
        .iter()
        .map(|expr| classify_hole(visitor, expr, deferred_failure).ok_or(expr))
        .collect()
}

fn classify_hole(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    deferred_failure: &mut Option<String>,
) -> Option<Input> {
    if let Expression::ConditionalExpression(cond) = unwrap_ts_wrappers(expr) {
        if let Some((id, columns, branch)) = parse_branch(visitor, cond) {
            if columns.iter().any(|c| c.list.is_some()) && deferred_failure.is_none() {
                *deferred_failure = visitor.missing_identifier(&cond.test);
            }
            return Some(Input::DomainBranch {
                id,
                columns,
                branch: Box::new(branch),
            });
        }
    } else if let Some((id, column)) = resolve_domain_column(visitor, expr) {
        if column.list.is_some() && deferred_failure.is_none() {
            *deferred_failure = visitor.missing_identifier(expr);
        }
        let start = expr.span().start;
        let base = piece::member(visitor, None, start, "");
        return Some(Input::Domain(Box::new(DomainHole {
            id,
            start,
            base,
            column,
        })));
    }
    if let Some(join) = join::classify(visitor, expr) {
        return Some(Input::Join(Box::new(join)));
    }
    recover_optional_hole(visitor, expr).map(Input::Clause)
}
