//! The value an assignment installs, before control flow decides whether it overwrites.

use super::holders::const_holder;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Classify the replacement value. Outer `None` cannot be judged at all;
/// inner `None` is a value the classifier read fully and found plain.
pub(super) fn classified(
    visitor: &ScopeVisitor<'_>,
    right: &Expression<'_>,
    arithmetic: bool,
) -> Option<Option<SiteArg>> {
    if arithmetic {
        return Some(None);
    }
    match unwrap_ts_wrappers(right) {
        Expression::Identifier(ident) => {
            if visitor.imported_names.contains(ident.name.as_str())
                && !visitor.shadowed_locally(ident.name.as_str())
            {
                return Some(Some(SiteArg::Imported(ident.name.to_string())));
            }
            match visitor
                .literal_objects
                .holder(&visitor.scopes, ident.name.as_str())
            {
                // An assignment copy inside a nested function reads its
                // source across the boundary exactly as a declaration copy
                // does: the guard belongs here, since the later use of the
                // assigned local cannot know.
                Some(Some(arg)) => Some(Some(
                    super::capture_guard::captured_read(
                        visitor,
                        ident.name.as_str(),
                        ident.span.start,
                        Some(arg),
                    )
                    .unwrap_or(SiteArg::Hidden),
                )),
                // An unreadable record is not a plain value: it cannot
                // be judged at all.
                Some(None) => None,
                None => Some(None),
            }
        }
        // The right side runs before this classification reads it, so a
        // replacement whose own evaluation writes is unreliable in both
        // directions, exactly as a declaration initializer is.
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ConditionalExpression(_)
            if super::pattern_writes::contains_mutation(right, visitor) =>
        {
            None
        }
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ConditionalExpression(_) => match const_holder(visitor, right) {
            Some(Holder::Arg(arg)) => Some(Some(arg)),
            Some(Holder::Unreadable) => None,
            None => Some(None),
        },
        _ => None,
    }
}
