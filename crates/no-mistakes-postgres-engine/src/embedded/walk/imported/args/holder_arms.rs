//! What one arm of a conditional object or array may hand a helper.

use super::holders::const_holder;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The classified value of one conditional arm: an object literal as in
/// [`const_holder`], a copied variable, or a nested conditional.
pub(super) fn arm_value(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<SiteArg> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(_) => match const_holder(visitor, expr)? {
            Holder::Arg(arg) => Some(arg),
            Holder::Unreadable => None,
        },
        Expression::Identifier(ident) => visitor
            .literal_objects
            .holder(&visitor.scopes, ident.name.as_str())?,
        Expression::ConditionalExpression(conditional) => {
            let then = arm_value(visitor, &conditional.consequent)?;
            let otherwise = arm_value(visitor, &conditional.alternate)?;
            Some(merge_arms(then, otherwise))
        }
        _ => None,
    }
}

/// What two possible values agree on. Equal values keep theirs; objects with
/// the same keys merge property by property; any other choice is hidden.
pub(super) fn merge_arms(then: SiteArg, otherwise: SiteArg) -> SiteArg {
    if then == otherwise {
        return then;
    }
    let (then, otherwise) = match (then, otherwise) {
        (SiteArg::Object(then), SiteArg::Object(otherwise)) => (then, otherwise),
        (SiteArg::OpenObject(then), SiteArg::OpenObject(otherwise)) => (then, otherwise),
        _ => return SiteArg::Hidden,
    };
    if then.len() != otherwise.len()
        || then
            .iter()
            .any(|(key, _)| !otherwise.iter().any(|(other, _)| other == key))
    {
        return SiteArg::Hidden;
    }
    // A spread written after a property may overwrite it, so the property's
    // effective value in one arm is what it and every later spread agree on.
    // Merging the bare values across arms whose spread ordering differs would
    // keep a certainty only one arm has.
    let effective = |props: &[(String, SiteArg)], at: usize| {
        let mut value = props[at].1.clone();
        for (name, spread) in &props[at + 1..] {
            if name == SPREAD {
                value = merge_arms(value, spread.clone());
            }
        }
        value
    };
    SiteArg::Object(
        then.iter()
            .enumerate()
            .map(|(at, (key, value))| {
                if key == SPREAD {
                    return (key.clone(), value.clone());
                }
                let mine = effective(&then, at);
                let other = otherwise
                    .iter()
                    .position(|(known, _)| known == key)
                    .map(|at| effective(&otherwise, at))
                    .unwrap_or(SiteArg::Hidden);
                (key.clone(), merge_arms(mine, other))
            })
            .collect(),
    )
}

/// What a destructured property of a fragment-holding object holds. Each
/// property present in the recorded object keeps its classification, so the
/// completion settles it exactly as if the object had been given whole.
pub(in crate::embedded::walk) fn destructured_holder(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
    key: &str,
) -> Option<Holder> {
    let Expression::Identifier(ident) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let arg = visitor
        .literal_objects
        .holder(&visitor.scopes, ident.name.as_str())??;
    let props = match &arg {
        SiteArg::Object(props) | SiteArg::OpenObject(props) => props,
        _ => return None,
    };
    let at = props.iter().position(|(name, _)| name == key)?;
    let mut value = props[at].1.clone();
    // A spread after the property may overwrite it: the read is what the two
    // agree on, and anything they disagree on is hidden.
    for (name, spread) in &props[at + 1..] {
        if name == SPREAD {
            value = merge_arms(value, spread.clone());
        }
    }
    (!matches!(value, SiteArg::Scalar | SiteArg::Plain)).then_some(Holder::Arg(value))
}

/// One assignment merged into the variable's record. Inside a branch the
/// variable may hold either value, so the records merge; straight-line code
/// overwrites. A value that cannot be classified hides what the variable held.
pub(in crate::embedded::walk) fn merge_assigned(
    visitor: &mut ScopeVisitor<'_>,
    name: &str,
    right: &Expression<'_>,
    plain_assign: bool,
) {
    let classified = || -> Option<SiteArg> {
        match unwrap_ts_wrappers(right) {
            Expression::Identifier(ident) => {
                if visitor.imported_names.contains(ident.name.as_str())
                    && !visitor.shadowed_locally(ident.name.as_str())
                {
                    return Some(SiteArg::Imported(ident.name.to_string()));
                }
                visitor
                    .literal_objects
                    .holder(&visitor.scopes, ident.name.as_str())?
            }
            _ => None,
        }
    };
    let scope_index = visitor
        .scopes
        .iter()
        .rposition(|scope| scope.contains_key(name));
    let Some(scope_index) = scope_index else {
        return;
    };
    let Some(existing) = visitor.literal_objects.holder(&visitor.scopes, name) else {
        return;
    };
    // A logical or arithmetic assignment keeps the old value or takes one the
    // operator builds; a nested function's assignment may never run at all.
    let overwrite = plain_assign
        && visitor.control_depth == 0
        && visitor.loop_depth == 0
        && !visitor.append_crosses_function(name);
    match (existing, classified()) {
        (Some(current), Some(new)) => {
            let merged = if overwrite {
                new
            } else {
                merge_arms(current, new)
            };
            visitor
                .literal_objects
                .note_holder(scope_index, name, Holder::Arg(merged));
        }
        (Some(current), None) if !overwrite => {
            visitor.literal_objects.note_holder(
                scope_index,
                name,
                Holder::Arg(merge_arms(current, SiteArg::Hidden)),
            );
        }
        (Some(_), None) => {
            visitor.literal_objects.forget_holder(scope_index, name);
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
