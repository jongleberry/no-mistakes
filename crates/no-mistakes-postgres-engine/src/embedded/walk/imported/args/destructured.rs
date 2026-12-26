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
    // Writes in the initializer's own evaluation reorder what it reads
    // exactly as writes in the pattern do: a property value read after the
    // write is not what the pre-evaluation classification saw.
    let writey = pattern_writey(pattern)
        || crate::embedded::walk::variants::switch::labels::contains_write(init);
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

/// Whether anything the pattern evaluates writes: a default or computed key
/// at any depth, since nested patterns evaluate in pattern order interleaved
/// with the reads exactly as the top level does.
fn pattern_writey(pattern: &oxc_ast::ast::ObjectPattern<'_>) -> bool {
    let scan = crate::embedded::walk::variants::switch::labels::contains_write;
    pattern.properties.iter().any(|property| {
        // A computed key evaluates in pattern order too, before the
        // properties after it read, exactly as a default does.
        property.key.as_expression().is_some_and(|key| scan(key)) || binding_writey(&property.value)
    })
}

fn binding_writey(pattern: &oxc_ast::ast::BindingPattern<'_>) -> bool {
    use oxc_ast::ast::BindingPattern as Pattern;
    let scan = crate::embedded::walk::variants::switch::labels::contains_write;
    match pattern {
        Pattern::AssignmentPattern(default) => {
            scan(&default.right) || binding_writey(&default.left)
        }
        Pattern::ObjectPattern(object) => pattern_writey(object),
        Pattern::ArrayPattern(array) => {
            array
                .elements
                .iter()
                .any(|element| match element.as_binding_pattern() {
                    Some(binding) => binding_writey(binding),
                    None => false,
                })
        }
        Pattern::BindingIdentifier(_) => false,
    }
}
