//! Conditional values handed to helper calls.

use super::{pattern_writes, value as classify_value};
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::ScopeVisitor;
use oxc_ast::ast::ConditionalExpression;

/// Both arms of a conditional may hold the value. An arm is at the
/// conditional's own depth, so object literals classify exactly as the
/// conditional itself does. When either arm may carry SQL, unequal arms stay a
/// bounded choice for the helper run rather than being bound as a plain scalar;
/// ordinary values keep the shared-shape merge.
pub(super) fn value(
    visitor: &ScopeVisitor<'_>,
    conditional: &ConditionalExpression<'_>,
    nested: bool,
) -> Option<SiteArg> {
    // The test evaluates before either arm: one that writes makes what the
    // arms read unproven exactly as a writey initializer does, whatever the
    // arms agree on.
    if pattern_writes::contains_mutation(&conditional.test, visitor) {
        return Some(SiteArg::Hidden);
    }
    let then = classify_value(visitor, &conditional.consequent, nested)?;
    let otherwise = classify_value(visitor, &conditional.alternate, nested)?;
    if then == otherwise {
        return Some(then);
    }
    if carries_sql(&then) || carries_sql(&otherwise) {
        return Some(SiteArg::Choice(vec![then, otherwise].into()));
    }
    Some(super::holder_arms::merge_arms(then, otherwise))
}

fn carries_sql(arg: &SiteArg) -> bool {
    arg.holds_fragment() || arg.holds_imported()
}
