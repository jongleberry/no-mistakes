//! `const` objects and arrays in variables, classified once at the declaration.
//!
//! A variable holding a SQL fragment, itself or in an object or array, must
//! not reach a helper as a plain value: the helper's tag may write it into the
//! text. The classification is the one an inline argument gets, with a spread
//! read as a [`SiteArg::OpenObject`], so the helper's text decides.
//! Only a value with something in it that looks like a fragment is recorded at
//! all: recording a plain one would poison every later use of the variable. A
//! part whose text is not known is a [`SiteArg::Hidden`]: a tag binding every
//! value still reads the query, only one writing a fragment into the text
//! refuses it.

use super::choice_merge::merge_sql_choice;
use super::holder_arms::arm_value;
use super::shaped::shaped_value;

mod containers;
pub(in crate::embedded::walk) use super::assigned::merge_assigned;
pub(in crate::embedded::walk) use super::capture_guard::captured_read;
pub(in crate::embedded::walk) use super::holder_copy::{finish_var_holder, note_visited_holder};
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Whether a reference to `name` here resolves to the file's import of it:
/// imported file-wide and not shadowed by a nested local binding — the same
/// resolution the classification paths already apply.
pub(in crate::embedded::walk) fn import_referenced(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    visitor.imported_names.contains(name) && !visitor.shadowed_locally(name)
}

/// The holder entry for a `const` object or array initializer, when something
/// in the value looks like a fragment. Plain values stay unrecorded, so an
/// options bag of numbers keeps reaching helpers as the scalar it is.
pub(in crate::embedded::walk) fn const_holder(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
) -> Option<Holder> {
    let shaped = |expr: &Expression<'_>| shaped_value(visitor, expr);
    match unwrap_ts_wrappers(init) {
        Expression::ObjectExpression(object) => containers::object_holder(visitor, object),
        Expression::ArrayExpression(array) => containers::array_holder(visitor, array),
        // A copy of a variable holds exactly what its original does, and an
        // imported name is what its export is, which the completion settles.
        Expression::Identifier(ident) => {
            match visitor
                .literal_objects
                .holder(&visitor.scopes, ident.name.as_str())
            {
                // Copying inside a nested function reads the source across a
                // boundary exactly as using it there would: the guard belongs
                // to the copy, since the later use of the local cannot know.
                Some(Some(arg)) => Some(Holder::Arg(
                    captured_read(visitor, ident.name.as_str(), ident.span.start, Some(arg))
                        .unwrap_or(SiteArg::Hidden),
                )),
                Some(None) => Some(Holder::Unreadable),
                // A parameter or local binding shadows the import: the copy
                // records the local's value, never the exporting module's.
                None => (visitor.imported_names.contains(ident.name.as_str())
                    && !visitor.shadowed_locally(ident.name.as_str()))
                .then(|| Holder::Arg(SiteArg::Imported(ident.name.to_string()))),
            }
        }
        // Each arm may be the object: provable alternatives stay correlated;
        // what cannot be correlated is hidden rather than bound as a scalar.
        Expression::ConditionalExpression(conditional) => {
            if !shaped(&conditional.consequent) && !shaped(&conditional.alternate) {
                return None;
            }
            // An arm without a fragment shape is proven plain, but the other
            // may still be the one — the union is unproven, so it merges as
            // hidden rather than dropping the holder whole.
            let hidden = || SiteArg::Hidden;
            match (
                arm_value(visitor, &conditional.consequent),
                arm_value(visitor, &conditional.alternate),
            ) {
                (Some(then), Some(otherwise)) => {
                    Some(Holder::Arg(merge_sql_choice(then, otherwise)))
                }
                (Some(then), None) => Some(Holder::Arg(merge_sql_choice(then, hidden()))),
                (None, Some(otherwise)) => Some(Holder::Arg(merge_sql_choice(hidden(), otherwise))),
                // The shape check above guarantees one arm looked like a
                // fragment; when neither yields a value that shape could not
                // be read, which is hidden too.
                (None, None) => Some(Holder::Arg(SiteArg::Hidden)),
            }
        }
        _ => None,
    }
}

/// Only a closed holder establishes which value the property selects.
pub(super) fn selected(object: SiteArg, name: &str) -> Option<SiteArg> {
    let SiteArg::Object(fields) = object else {
        return None;
    };
    fields
        .iter()
        .rev()
        .find(|(key, _)| key == name)
        .map(|(_, arg)| arg.clone())
}

pub(super) fn member(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
) -> Option<SiteArg> {
    // A call can replace even a known scalar, through any alias of the root.
    let read = crate::embedded::tags::fragments::Read::of(expression);
    if visitor.functions.imported_sql_tags().writes_fragments() {
        if let Some(read) = &read {
            let root = read.root.name.as_str();
            let write = visitor.fragment_written(read);
            if visitor.call_may_write(root, read.root.span.start) || write.is_some() {
                if super::capture_guard::has_fragment_holder(visitor, root) {
                    return None;
                }
                if let Some(write) = write {
                    return match write {
                        SiteArg::WrittenImports(_) => scalar(visitor, expression).map(|_| write),
                        _ => None,
                    };
                }
            }
        }
    }
    match super::value(visitor, &member.object, false) {
        Some(object) => match selected(object, member.property.name.as_str()) {
            Some(SiteArg::Hidden) => scalar(visitor, expression).or(Some(SiteArg::Hidden)),
            Some(value) => Some(value),
            None => scalar(visitor, expression),
        },
        None => {
            // Only a lexical read can recover a plain sibling after the parent
            // failed. An unsupported inline expression has no binding to check.
            let read = read?;
            // An earlier use can invalidate the whole holder even when the
            // selected sibling is unchanged. The lexical check below rejects
            // writes to the selected path through the holder or its aliases.
            let name = read.root.name.as_str();
            if read.called
                || visitor
                    .literal_objects
                    .is_mutable_holder(&visitor.scopes, name)
            {
                return None;
            }
            scalar(visitor, expression)
        }
    }
}

/// An identifier argument: a builder refuses the text, a recorded holder
/// answers with what it holds, an import is its export to read, and a remaining
/// identifier binds as a scalar only if it cannot hold a SQL fragment.
pub(super) fn identifier_arg(
    visitor: &ScopeVisitor<'_>,
    ident: &oxc_ast::ast::IdentifierReference<'_>,
    expression: &Expression<'_>,
) -> Option<SiteArg> {
    if super::is_builder(visitor, ident.name.as_str()) {
        return None;
    }
    let name = ident.name.as_str();
    if let Some(held) = visitor.literal_objects.holder(&visitor.scopes, name) {
        return captured_read(visitor, name, ident.span.start, held);
    }
    // An import's export is the completion's to read: a proven scalar
    // binds, a fragment is read, anything else refuses the text.
    if visitor.imported_names.contains(ident.name.as_str())
        && !visitor.shadowed_locally(ident.name.as_str())
    {
        return Some(SiteArg::Imported(ident.name.to_string()));
    }
    if !visitor.functions.imported_sql_tags().writes_fragments() {
        return Some(SiteArg::Scalar);
    }
    scalar(visitor, expression)
}

// The lexical scan can prove a fragment exists even when no recoverable
// text was stored for an alias. Never turn that gap into a scalar argument.
fn scalar(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>) -> Option<SiteArg> {
    use super::super::super::resolve::compose::tag_shadowed;
    use crate::embedded::tags::fragments::holds_fragment;
    (!holds_fragment(
        expression,
        false,
        &mut |name| tag_shadowed(name, visitor),
        visitor.functions.imported_sql_tags(),
    ))
    .then_some(SiteArg::Scalar)
}
