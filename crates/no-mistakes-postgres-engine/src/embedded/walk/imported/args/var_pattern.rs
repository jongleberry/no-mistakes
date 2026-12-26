//! What a destructuring var declarator does to the holders it reuses.

use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use oxc_ast::ast::BindingPattern;

/// What a destructuring var declarator does to the holders it reuses. A var
/// rebinds in its owning function scope exactly as a plain one does, so what
/// the pattern reads replaces whatever the binding held.
pub(super) fn note_var_pattern(
    visitor: &mut ScopeVisitor<'_>,
    declarator: &oxc_ast::ast::VariableDeclarator<'_>,
) {
    crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
        visitor
            .literal_objects
            .mutable_holders
            .insert(name.to_string());
    });
    let uncertain =
        visitor.control_depth > 0 || visitor.loop_depth > 0 || visitor.caught_effect_depth > 0;
    match (&declarator.id, &declarator.init) {
        (BindingPattern::ObjectPattern(pattern), Some(init)) => {
            // Under uncertain control flow the initializer may never run, so
            // the install is the merge of both paths, not the overwrite —
            // exactly as merge_assigned answers for the plain var.
            if uncertain {
                invalidate_pattern_bindings(visitor, &declarator.id);
            } else {
                super::destructured::note_destructured(visitor, pattern, init, true);
            }
        }
        // An array-pattern replacement rebinds exactly as the object form
        // does, but the positional reads have no key classification to
        // settle: every binding it reuses is unproven after it, whether the
        // element was plain or a fragment.
        (BindingPattern::ArrayPattern(_), Some(_)) => {
            invalidate_pattern_bindings(visitor, &declarator.id);
        }
        _ => {}
    }
}

/// Every name the pattern binds becomes unreadable in its owning scope: the
/// unproven replacement a repeated var or an uncertain install is.
fn invalidate_pattern_bindings(visitor: &mut ScopeVisitor<'_>, pattern: &BindingPattern<'_>) {
    crate::embedded::walk::resolve::for_each_bound_name(pattern, &mut |name| {
        let target = super::destructured::owning_scope(visitor, name, true);
        visitor
            .literal_objects
            .note_holder(target, name, Holder::Unreadable);
    });
}
