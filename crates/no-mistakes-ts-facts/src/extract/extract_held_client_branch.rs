use super::extract_held_client_binding::invalidate_expression_writes;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::Exits;
use super::extract_held_client_hold::narrow_checkout;
use super::extract_held_client_hold::{clone_at, union_holds, union_keyed, Hold};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IfStatement};
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

// Which truthiness of the branch condition keeps a conditional alias live.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Arm {
    Positive,
    Negative,
}

impl Arm {
    fn flip(self) -> Self {
        match self {
            Arm::Positive => Arm::Negative,
            Arm::Negative => Arm::Positive,
        }
    }
}

// An alias that survives a branch join on only one side of its condition.
// Bounded path sensitivity: only bare-identifier tests (with optional `!`
// inversion) correlate, a write to the condition identifier invalidates the
// provenance, and a second unrelated join drops entries it cannot represent.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct ConditionalAlias {
    pub(super) name: String,
    pub(super) key: String,
    pub(super) arm: Arm,
}

// Bare identifier tests correlate across conditionals: `x` or any run of
// leading `!` operators. Returns the identifier and whether the written
// consequent is the condition's positive arm.
pub(super) fn test_key(test: &Expression<'_>) -> Option<(String, bool)> {
    let mut expr = unwrap_ts_wrappers(test);
    let mut inverted = false;
    while let Expression::UnaryExpression(unary) = expr {
        if unary.operator != UnaryOperator::LogicalNot {
            return None;
        }
        inverted = !inverted;
        expr = unwrap_ts_wrappers(&unary.argument);
    }
    match expr {
        Expression::Identifier(id) => Some((id.name.to_string(), !inverted)),
        _ => None,
    }
}

// Entering the arm of a conditional whose test correlates with recorded
// provenance: aliases live on this arm become unconditional here, aliases
// live only on the other arm cannot occur here.
pub(super) fn resolve_arm(holds: &mut [Hold], key: &str, positive: bool) {
    let arm = if positive {
        Arm::Positive
    } else {
        Arm::Negative
    };
    for hold in holds {
        let mut promoted = Vec::new();
        hold.conditional.retain(|entry| {
            if entry.key != key {
                return true;
            }
            if entry.arm == arm {
                promoted.push(entry.name.clone());
            }
            false
        });
        for name in promoted {
            if !hold.names.iter().any(|held| held == &name) {
                hold.names.push(name);
            }
        }
    }
}

// A write to the condition identifier breaks the correlation between the join
// that recorded provenance and any later conditional, so the entries can no
// longer be trusted. Dropping them over-reports, never under-reports.
pub(super) fn invalidate_key(holds: &mut [Hold], written: &str) {
    for hold in holds {
        hold.conditional.retain(|entry| entry.key != written);
    }
}

pub(super) fn clear_name(holds: &mut [Hold], name: &str) {
    for hold in holds {
        hold.conditional.retain(|entry| entry.name != name);
    }
}

// Merge two arms of a join that carries no correlating condition: entries
// survive only when both arms agree on their constraint exactly.
pub(super) fn merge_plain(left: &mut Hold, right: &Hold) {
    left.conditional
        .retain(|entry| right.conditional.iter().any(|other| other == entry));
}

// Merge two arms of a correlated conditional join. `left` is the written
// consequent arm; `consequent_positive` says whether that arm is the
// condition's positive side. Names live in only one arm become conditional
// on this join's condition instead of being forgotten.
pub(super) fn merge_branch(left: &mut Hold, right: &Hold, key: &str, consequent_positive: bool) {
    let left_arm = if consequent_positive {
        Arm::Positive
    } else {
        Arm::Negative
    };
    let right_arm = left_arm.flip();
    let mut conditional = Vec::new();
    for name in &left.names {
        if !right.names.iter().any(|held| held == name) {
            conditional.push(ConditionalAlias {
                name: name.clone(),
                key: key.to_owned(),
                arm: left_arm,
            });
        }
    }
    for name in &right.names {
        if !left.names.iter().any(|held| held == name) {
            conditional.push(ConditionalAlias {
                name: name.clone(),
                key: key.to_owned(),
                arm: right_arm,
            });
        }
    }
    for entry in left.conditional.iter().chain(right.conditional.iter()) {
        if entry.key == *key {
            continue;
        }
        let both = left.conditional.iter().any(|other| other == entry)
            && right.conditional.iter().any(|other| other == entry);
        if both && !conditional.contains(entry) {
            conditional.push(entry.clone());
        }
    }
    left.conditional = conditional;
}

impl Flow<'_> {
    pub(super) fn cover_if(
        &mut self,
        branch: &IfStatement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        end: u32,
    ) -> bool {
        self.cover_until(active, branch.test.span().end);
        invalidate_expression_writes(&mut self.write_counts, active, &branch.test);
        let key = test_key(&branch.test);
        let writes_at_entry = key.as_ref().map(|(name, _)| {
            (
                name.clone(),
                self.write_counts.get(name).copied().unwrap_or(0),
            )
        });
        let mut then_holds = clone_at(active, branch.consequent.span().start);
        if let Some((name, consequent_positive)) = &key {
            resolve_arm(&mut then_holds, name, *consequent_positive);
            resolve_arm(active, name, !consequent_positive);
        }
        narrow_checkout(&branch.test, &mut then_holds, active);
        let then_normal = self.one(&branch.consequent, &mut then_holds, exits);
        let else_normal = branch.alternate.as_ref().is_none_or(|alt| {
            *active = clone_at(active, alt.span().start);
            self.one(alt, active, exits)
        });
        // A write to the condition inside either arm breaks the
        // correlation: the same paths need not branch the same way at a
        // later matching conditional.
        let key_valid = writes_at_entry.as_ref().is_some_and(|(name, count)| {
            self.write_counts.get(name).copied().unwrap_or(0) == *count
        });
        *active = match (&key, key_valid) {
            (Some((name, consequent_positive)), true) => union_keyed(
                then_holds,
                std::mem::take(active),
                end,
                Some((name, *consequent_positive)),
            ),
            _ => union_holds(then_holds, std::mem::take(active), end),
        };
        then_normal || else_normal
    }
}
