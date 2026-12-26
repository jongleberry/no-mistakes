//! One assignment merged into a variable's holder record.

use super::holder_arms::{destructured_holder, merge_arms};
use super::holders::const_holder;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// One assignment merged into the variable's record. Inside a branch the
/// variable may hold either value, so the records merge; straight-line code
/// overwrites. A value that cannot be classified hides what the variable held.
pub(in crate::embedded::walk) fn merge_assigned(
    visitor: &mut ScopeVisitor<'_>,
    name: &str,
    right: &Expression<'_>,
    plain_assign: bool,
) {
    // An assignment copying a variable shares its object exactly as a
    // declaration copy does, so the names alias the same way.
    if let Expression::Identifier(source) = unwrap_ts_wrappers(right) {
        if !visitor.imported_names.contains(source.name.as_str())
            && visitor
                .literal_objects
                .holder(&visitor.scopes, source.name.as_str())
                .is_some()
        {
            visitor
                .literal_objects
                .holder_aliases
                .push((name.to_string(), source.name.to_string()));
        }
    }
    // Outer `None` cannot be judged at all; inner `None` is a value the
    // classifier read fully and found plain.
    let classified = || -> Option<Option<SiteArg>> {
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
                    Some(Some(arg)) => Some(Some(arg)),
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
                if crate::embedded::walk::variants::switch::labels::contains_write(right) =>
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
    };
    let writey = matches!(
        unwrap_ts_wrappers(right),
        Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ConditionalExpression(_)
    ) && crate::embedded::walk::variants::switch::labels::contains_write(right);
    let scope_index = visitor
        .scopes
        .iter()
        .rposition(|scope| scope.contains_key(name));
    let Some(scope_index) = scope_index else {
        return;
    };
    // No record and an unreadable one both flatten to `None` here: the
    // match decides from the replacement either way.
    let existing = visitor
        .literal_objects
        .holder(&visitor.scopes, name)
        .flatten();
    // A logical or arithmetic assignment keeps the old value or takes one the
    // operator builds; a nested function's assignment may never run at all.
    let overwrite = plain_assign
        && visitor.control_depth == 0
        && visitor.loop_depth == 0
        && !visitor.append_crosses_function(name);
    let hidden = |visitor: &mut ScopeVisitor<'_>| {
        visitor
            .literal_objects
            .note_holder(scope_index, name, Holder::Arg(SiteArg::Hidden));
    };
    match (existing, classified()) {
        (Some(current), Some(Some(new))) => {
            let merged = if overwrite {
                new
            } else {
                merge_arms(current, new)
            };
            visitor
                .literal_objects
                .note_holder(scope_index, name, Holder::Arg(merged));
        }
        // A plain replacement is the end of the fragment only when it is
        // certain; anything else the branch may still run leaves the value
        // unproven, so the uncertainty hides the record at the use.
        (Some(_), Some(None)) if overwrite => {
            visitor.literal_objects.forget_holder(scope_index, name);
        }
        (Some(current), None) if !overwrite => {
            visitor.literal_objects.note_holder(
                scope_index,
                name,
                Holder::Arg(merge_arms(current, SiteArg::Hidden)),
            );
        }
        (Some(_), None) => hidden(visitor),
        // The plain non-overwrite case is what remains here, and it is the
        // same uncertainty the branch above merges.
        (Some(current), Some(None)) => {
            visitor.literal_objects.note_holder(
                scope_index,
                name,
                Holder::Arg(merge_arms(current, SiteArg::Hidden)),
            );
        }
        // A replacement the write scan cannot judge leaves the value
        // unproven even where nothing was recorded before: the object may
        // hold a fragment the post-walk read cannot see.
        (None, None) if writey => {
            visitor
                .literal_objects
                .note_holder(scope_index, name, Holder::Unreadable);
        }
        // A fragment-shaped replacement introduces a record even where the
        // binding had none — including one a plain overwrite just ended. In a
        // branch the old value may still be the one, so it merges as hidden.
        (None, Some(Some(new))) => {
            let installed = if overwrite {
                new
            } else {
                merge_arms(new, SiteArg::Hidden)
            };
            visitor
                .literal_objects
                .note_holder(scope_index, name, Holder::Arg(installed));
        }
        (None, _) => {}
    }
}

/// Each destructured property of an object pattern records what it holds, so
/// `const { filter } = options` settles exactly as the object would.
pub(in crate::embedded::walk) fn note_destructured(
    visitor: &mut ScopeVisitor<'_>,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    init: &Expression<'_>,
) {
    let scope_index = visitor.scopes.len().saturating_sub(1);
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
        if let Some(holder) = destructured_holder(visitor, init, key) {
            visitor
                .literal_objects
                .note_holder(scope_index, local.name.as_str(), holder);
        }
    }
}
