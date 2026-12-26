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
        // A conditional selecting a holder inside a nested function reads it
        // across the boundary exactly as a copy does: the arm is unproven when
        // the capture is uncertain, whichever arm the condition picks.
        Expression::Identifier(ident) => super::capture_guard::captured_read(
            visitor,
            ident.name.as_str(),
            ident.span.start,
            visitor
                .literal_objects
                .holder(&visitor.scopes, ident.name.as_str())?,
        ),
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
    // Repeated keys collapse to their last definition, so the shapes the
    // merge compares are the sets of distinct keys, not the raw entries.
    let distinct = |props: &[(String, SiteArg)]| {
        props
            .iter()
            .map(|(key, _)| key.clone())
            .collect::<std::collections::BTreeSet<_>>()
    };
    if distinct(&then) != distinct(&otherwise) {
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
    // A repeated property reads its last definition at runtime in either
    // arm, so only the last occurrence of a key carries its value into the
    // merge — the same semantics the destructuring classifier applies.
    SiteArg::Object(
        then.iter()
            .enumerate()
            .filter(|(at, (key, _))| {
                key == SPREAD || !then[at + 1..].iter().any(|(name, _)| name == key)
            })
            .map(|(at, (key, value))| {
                if key == SPREAD {
                    return (key.clone(), value.clone());
                }
                let mine = effective(&then, at);
                let other = otherwise
                    .iter()
                    .rposition(|(known, _)| known == key)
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
    let arg = match unwrap_ts_wrappers(init) {
        Expression::Identifier(ident) => {
            let holder = visitor
                .literal_objects
                .holder(&visitor.scopes, ident.name.as_str())?;
            // A recorded but unreadable object leaves every property of it
            // unproven.
            let Some(arg) = holder else {
                return Some(Holder::Unreadable);
            };
            // Destructuring inside a nested function reads the source across
            // the boundary exactly as copying it does: when that read is
            // uncertain every property out of it is unproven, whatever the
            // declaration recorded.
            if super::capture_guard::capture_uncertain(
                visitor,
                ident.name.as_str(),
                ident.span.start,
            ) {
                return Some(Holder::Unreadable);
            }
            arg
        }
        // An inline literal is its own classification: destructuring it reads
        // the properties it declares exactly as the object would.
        Expression::ObjectExpression(_) => match const_holder(visitor, init)? {
            Holder::Arg(arg) => arg,
            Holder::Unreadable => return Some(Holder::Unreadable),
        },
        _ => return None,
    };
    let props = match &arg {
        SiteArg::Object(props) | SiteArg::OpenObject(props) => props,
        _ => return None,
    };
    // A repeated property reads its last definition at runtime, exactly as
    // the member read the helper evaluator settles does.
    let at = props.iter().rposition(|(name, _)| name == key)?;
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
