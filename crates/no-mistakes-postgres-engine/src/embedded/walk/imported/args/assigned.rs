//! One assignment merged into a variable's holder record.

use super::choice_merge::merge_sql_choice;
use super::holder_arms::merge_arms;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

/// One assignment merged into the variable's record. Inside a branch the
/// variable may hold either value, so the records merge; straight-line code
/// overwrites. A value that cannot be classified hides what the variable held.
pub(in crate::embedded::walk) fn merge_assigned(
    visitor: &mut ScopeVisitor<'_>,
    name: &str,
    right: &Expression<'_>,
    operator: oxc_ast::ast::AssignmentOperator,
) {
    // An arithmetic or bitwise compound produces a primitive whatever the
    // operands held, so it overwrites exactly as a plain assignment of a
    // plain value does; only the logical compounds may keep the old value.
    let arithmetic = !matches!(
        operator,
        oxc_ast::ast::AssignmentOperator::Assign
            | oxc_ast::ast::AssignmentOperator::LogicalAnd
            | oxc_ast::ast::AssignmentOperator::LogicalOr
            | oxc_ast::ast::AssignmentOperator::LogicalNullish
    );
    let plain_assign = matches!(operator, oxc_ast::ast::AssignmentOperator::Assign) || arithmetic;
    // An assignment copying a variable shares its object exactly as a
    // declaration copy does, so the names alias the same way.
    if let Expression::Identifier(source) = unwrap_ts_wrappers(right) {
        if !super::holders::import_referenced(visitor, source.name.as_str())
            && visitor
                .literal_objects
                .holder(&visitor.scopes, source.name.as_str())
                .is_some()
        {
            visitor
                .literal_objects
                .push_holder_alias(&visitor.scopes, name, source.name.as_str());
        }
    }
    let classified = super::assigned_value::classified(visitor, right, arithmetic);
    let writey = matches!(
        unwrap_ts_wrappers(right),
        Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ConditionalExpression(_)
    ) && super::pattern_writes::contains_mutation(right, visitor);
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
    // A catch handler runs only when its try block throws, so its assignments
    // may never happen either: the merge, not the overwrite, is what survives.
    let overwrite = plain_assign
        && visitor.control_depth == 0
        && visitor.loop_depth == 0
        && visitor.caught_effect_depth == 0
        && !visitor.append_crosses_function(name);
    let control_choice = matches!(operator, oxc_ast::ast::AssignmentOperator::Assign)
        && visitor.control_depth == 1
        && visitor.loop_depth == 0
        && visitor.caught_effect_depth == 0
        && !visitor.append_crosses_function(name)
        && visitor.optional_write == Some(right.span());
    let merge = |current, new| {
        if control_choice {
            merge_sql_choice(current, new)
        } else {
            merge_arms(current, new)
        }
    };
    let hidden = |visitor: &mut ScopeVisitor<'_>| {
        visitor
            .literal_objects
            .note_holder(scope_index, name, Holder::Arg(SiteArg::Hidden));
    };
    match (existing, classified) {
        (Some(current), Some(Some(new))) => {
            let merged = if overwrite { new } else { merge(current, new) };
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
                Holder::Arg(merge(current, SiteArg::Hidden)),
            );
        }
        (Some(_), None) => hidden(visitor),
        // The plain non-overwrite case is what remains here, and it is the
        // same uncertainty the branch above merges.
        (Some(current), Some(None)) => {
            visitor.literal_objects.note_holder(
                scope_index,
                name,
                Holder::Arg(merge(current, SiteArg::Hidden)),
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
                merge(new, SiteArg::Hidden)
            };
            visitor
                .literal_objects
                .note_holder(scope_index, name, Holder::Arg(installed));
        }
        (None, _) => {}
    }
}
