//! The recording of what a declared variable holds for a helper call.

use super::holders::const_holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// What the declared variable holds, and when it copies another variable the
/// alias of the two names: one object behind both, so a mutation through
/// either must reach the records of them all.
pub(in crate::embedded::walk) fn note_var_holder(
    visitor: &mut ScopeVisitor<'_>,
    init: &Expression<'_>,
    scope_index: usize,
    name: &str,
) {
    let Some(holder) = const_holder(visitor, init) else {
        return;
    };
    if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
        // Copying is a read, not a mutation: the reference must not poison
        // what the source holds, or every copy would die in its own
        // declaration — and through the alias, take the copy with it.
        visitor.literal_objects.read_spans.push(source.span.start);
        // An imported name is not a variable here: poisoning it is noise, and
        // cascading the noise into the local copy would kill what it holds.
        if !visitor.imported_names.contains(source.name.as_str()) {
            visitor
                .literal_objects
                .holder_aliases
                .push((name.to_string(), source.name.to_string()));
        }
    }
    visitor
        .literal_objects
        .note_holder(scope_index, name, holder);
}
