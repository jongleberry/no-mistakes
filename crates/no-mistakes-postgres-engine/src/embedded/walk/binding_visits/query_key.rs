use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// A computed write is harmless only when its key is a known other property.
pub(super) fn may_write_query(key: &Expression<'_>, names: &[String]) -> bool {
    !matches!(
        unwrap_ts_wrappers(key),
        Expression::StringLiteral(literal) if !names.iter().any(|name| name == no_mistakes_ts_facts::ast::js_literal(literal).as_ref())
    )
}

pub(super) fn may_write_boundary(key: &Expression<'_>) -> bool {
    !matches!(unwrap_ts_wrappers(key), Expression::StringLiteral(literal)
        if !matches!(no_mistakes_ts_facts::ast::js_literal(literal).as_ref(), "commit" | "rollback"))
}
