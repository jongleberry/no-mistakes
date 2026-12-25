use super::super::super::ScopeVisitor;
use crate::embedded::tags::interpolating_untrusted_tag;
use oxc_ast::ast::Expression;

pub(in crate::embedded::walk::resolve) fn untrusted_tag(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
) -> bool {
    interpolating_untrusted_tag(
        expr,
        &mut |name| tag_shadowed(name, visitor),
        visitor.functions.imported_sql_tags(),
    )
}

/// Whether `name` is untrustworthy as a tagged template's own trusted-tag
/// reference — either a lexical shadow at a nested scope
/// ([`ScopeVisitor::shadowed_locally`]), or a top-level rebinding away from a
/// same-file helper's trusted meaning ([`functions::LocalFunctions::is_tag_shadowed`]).
/// Resolution routed through an intermediate same-file helper body already
/// combines both checks (`functions::resolve_named`'s own `is_shadowed`);
/// this mirrors that for calls and tags resolved directly here, without an
/// intermediate helper.
pub(in crate::embedded::walk) fn tag_shadowed(name: &str, visitor: &ScopeVisitor<'_>) -> bool {
    visitor.shadowed_locally(name) || visitor.functions.is_tag_shadowed(name)
}
