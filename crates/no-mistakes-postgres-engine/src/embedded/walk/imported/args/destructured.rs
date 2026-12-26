//! Destructured object-pattern properties recorded into the holder table.

use super::holder_arms::destructured_holder;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Each destructured property of an object pattern records what it holds, so
/// `const { filter } = options` settles exactly as the object would.
pub(in crate::embedded::walk) fn note_destructured(
    visitor: &mut ScopeVisitor<'_>,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    init: &Expression<'_>,
) {
    let scope_index = visitor.scopes.len().saturating_sub(1);
    // The destructuring read copies values out exactly as a copy does — the
    // records it writes are what track the sharing — so it must not poison
    // what the source holds.
    if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
        visitor.literal_objects.read_spans.push(source.span.start);
    }
    // A default evaluates when its property is undefined, before the
    // properties after it read: one that writes reorders what every sibling
    // captures, exactly as a writey object literal does for its own readers.
    // Nothing the pattern binds is proven then.
    let writey = pattern.properties.iter().any(|property| {
        let scan = crate::embedded::walk::variants::switch::labels::contains_write;
        // A computed key evaluates in pattern order too, before the properties
        // after it read, exactly as a default does.
        let key_writey = property.key.as_expression().is_some_and(|key| scan(key));
        key_writey
            || matches!(
                &property.value,
                oxc_ast::ast::BindingPattern::AssignmentPattern(default)
                    if scan(&default.right)
            )
    });
    for property in &pattern.properties {
        let (oxc_ast::ast::BindingPattern::BindingIdentifier(local), key) =
            (&property.value, &property.key)
        else {
            continue;
        };
        let key = match key {
            oxc_ast::ast::PropertyKey::StaticIdentifier(name) => name.name.as_str(),
            _ => continue,
        };
        if writey {
            visitor.literal_objects.note_holder(
                scope_index,
                local.name.as_str(),
                crate::embedded::walk::const_literals::Holder::Unreadable,
            );
            continue;
        }
        if let Some(holder) = destructured_holder(visitor, init, key) {
            // A destructured object or array is the one object behind the
            // source's property, not a copy of it: a mutation reaching the
            // source reaches what the local shares. Scalars copy by value and
            // need no edge.
            if matches!(
                holder,
                Holder::Arg(SiteArg::Object(_))
                    | Holder::Arg(SiteArg::OpenObject(_))
                    | Holder::Arg(SiteArg::Array(_))
            ) {
                if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
                    visitor
                        .literal_objects
                        .holder_aliases
                        .push((local.name.to_string(), source.name.to_string()));
                }
            }
            visitor
                .literal_objects
                .note_holder(scope_index, local.name.as_str(), holder);
        }
    }
}
