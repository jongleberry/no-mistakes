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

use super::holder_arms::{arm_value, merge_arms};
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
        // Each arm may be the object: what they agree on is certain, anything
        // else is hidden rather than bound as a plain scalar.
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
                (Some(then), Some(otherwise)) => Some(Holder::Arg(merge_arms(then, otherwise))),
                (Some(then), None) => Some(Holder::Arg(merge_arms(then, hidden()))),
                (None, Some(otherwise)) => Some(Holder::Arg(merge_arms(hidden(), otherwise))),
                // The shape check above guarantees one arm looked like a
                // fragment; when neither yields a value that shape could not
                // be read, which is hidden too.
                (None, None) => Some(Holder::Arg(SiteArg::Hidden)),
            }
        }
        _ => None,
    }
}

/// An identifier argument: a builder refuses the text, a recorded holder
/// answers with what it holds, an import is its export to read, anything
/// else binds as a scalar.
pub(super) fn identifier_arg(
    visitor: &ScopeVisitor<'_>,
    ident: &oxc_ast::ast::IdentifierReference<'_>,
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
    Some(SiteArg::Scalar)
}
