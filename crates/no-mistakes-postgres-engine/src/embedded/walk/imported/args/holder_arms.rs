//! What one arm of a conditional object or array may hand a helper.

use super::holders::const_holder;
use crate::embedded::helpers::dag::{Container, Pairs};
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The classified value of one conditional arm: an object literal as in
/// [`const_holder`], a copied variable or import, or a nested conditional.
pub(super) fn arm_value(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<SiteArg> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(_) => match const_holder(visitor, expr)? {
            Holder::Arg(arg) => Some(arg),
            Holder::Unreadable => None,
        },
        // A conditional selecting a holder inside a nested function reads it
        // across the boundary exactly as a copy does: the arm is unproven when
        // the capture is uncertain, whichever arm the condition picks.
        Expression::Identifier(ident) => {
            if super::holders::import_referenced(visitor, ident.name.as_str()) {
                Some(SiteArg::Imported(ident.name.to_string()))
            } else {
                super::capture_guard::captured_read(
                    visitor,
                    ident.name.as_str(),
                    ident.span.start,
                    visitor
                        .literal_objects
                        .holder(&visitor.scopes, ident.name.as_str())?,
                )
            }
        }
        Expression::ConditionalExpression(conditional) => {
            let then = arm_value(visitor, &conditional.consequent)?;
            let otherwise = arm_value(visitor, &conditional.alternate)?;
            Some(merge_arms(then, otherwise))
        }
        _ => None,
    }
}

/// One arm's properties indexed for the merge: each key's last position —
/// a repeated property reads its last definition at runtime — and the sparse
/// spread positions, so a spread-free arm answers a property in one lookup.
struct ArmIndex<'a> {
    props: &'a [(String, SiteArg)],
    keyed: crate::fx::FxHashMap<&'a str, usize>,
    spreads: Vec<usize>,
}

impl<'a> ArmIndex<'a> {
    fn build(props: &'a [(String, SiteArg)]) -> Self {
        let mut keyed = crate::fx::FxHashMap::default();
        let mut spreads = Vec::new();
        for (at, (name, _)) in props.iter().enumerate() {
            if name == SPREAD {
                spreads.push(at);
            } else {
                keyed.insert(name.as_str(), at);
            }
        }
        Self {
            props,
            keyed,
            spreads,
        }
    }

    /// The property's effective value: what it and every spread written
    /// after it agree on, since the spread may overwrite it.
    fn effective(
        &self,
        at: usize,
        merged: &mut Pairs<SiteArg>,
        equal: &mut Pairs<bool>,
    ) -> SiteArg {
        let mut value = self.props[at].1.clone();
        for &position in &self.spreads[self.spreads.partition_point(|&pos| pos <= at)..] {
            value = merge(&value, &self.props[position].1, merged, equal);
        }
        value
    }
}

/// What two possible values agree on. Equal values keep theirs; objects with
/// the same keys merge property by property; any other choice is hidden.
pub(super) fn merge_arms(then: SiteArg, otherwise: SiteArg) -> SiteArg {
    // Keep the inputs alive throughout the walk. The result memo also owns
    // every intermediate object produced while applying spreads, so none of
    // the identities used by either table can be recycled during the merge.
    merge(
        &then,
        &otherwise,
        &mut Pairs::default(),
        &mut Pairs::default(),
    )
}

fn merge(
    then: &SiteArg,
    otherwise: &SiteArg,
    merged: &mut Pairs<SiteArg>,
    equal: &mut Pairs<bool>,
) -> SiteArg {
    then.pair(
        otherwise,
        merged,
        || then.clone(),
        |merged| {
            // Remember unequal subtrees too. A fresh comparison at every level
            // would repeatedly descend to the first differing leaf.
            if then.same(otherwise, equal) {
                return then.clone();
            }
            merge_objects(then, otherwise, merged, equal)
        },
    )
}

fn merge_objects(
    then: &SiteArg,
    otherwise: &SiteArg,
    merged: &mut Pairs<SiteArg>,
    equal: &mut Pairs<bool>,
) -> SiteArg {
    let (then, otherwise) = match (then, otherwise) {
        (SiteArg::Object(then), SiteArg::Object(otherwise)) => (then, otherwise),
        (SiteArg::OpenObject(then), SiteArg::OpenObject(otherwise)) => (then, otherwise),
        _ => return SiteArg::Hidden,
    };
    let mine = ArmIndex::build(then);
    let other = ArmIndex::build(otherwise);
    // Repeated keys collapse to their last definition, so the shapes the
    // merge compares are the sets of distinct keys, not the raw entries:
    // the same cardinality with one side inside the other is the same set.
    let same_keys = mine.keyed.len() == other.keyed.len()
        && mine.keyed.keys().all(|key| other.keyed.contains_key(key));
    if !same_keys {
        return SiteArg::Hidden;
    }
    // Only the last occurrence of a key carries its value into the merge —
    // the same semantics the destructuring classifier applies. Merging the
    // bare values across arms whose spread ordering differs would keep a
    // certainty only one arm has, so each side reads its effective value.
    SiteArg::Object(
        then.iter()
            .enumerate()
            .filter(|(at, (key, _))| key == SPREAD || mine.keyed.get(key.as_str()) == Some(at))
            .map(|(at, (key, value))| {
                if key == SPREAD {
                    return (key.clone(), value.clone());
                }
                let mine = mine.effective(at, merged, equal);
                let other = other
                    .keyed
                    .get(key.as_str())
                    .map(|&at| other.effective(at, merged, equal))
                    .unwrap_or(SiteArg::Hidden);
                (key.clone(), merge(&mine, &other, merged, equal))
            })
            .collect(),
    )
}

/// What a destructured property read proves about the binding it writes.
pub(in crate::embedded::walk) enum Destructured {
    /// The read classifies — the record it writes is this one.
    Classified(Holder),
    /// The read is proven plain or undefined: a replacement by it ends the
    /// fragment the binding held, exactly as a plain assignment does.
    Plain,
    /// The read cannot be judged: a replacement by it leaves what the binding
    /// held unproven, exactly as an unclassifiable assignment does.
    Unproven,
}

#[cfg(test)]
mod tests;
