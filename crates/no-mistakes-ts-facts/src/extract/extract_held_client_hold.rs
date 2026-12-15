use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_branch::{merge_branch, merge_plain, ConditionalAlias};
use crate::extract::CallableId;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Hold {
    pub(super) names: Vec<String>,
    /// Aliases of this checkout hidden by a nested local that redeclares the name.
    pub(super) hidden: Vec<String>,
    pub(super) conditional: Vec<ConditionalAlias>,
    pub(super) connect_call_start: u32,
    pub(super) connect_call_end: u32,
    pub(super) start: u32,
    pub(super) end: u32,
}

pub(super) fn extend(active: &mut [Hold], end: u32) {
    for hold in active {
        hold.end = end;
    }
}

pub(super) fn close_name(
    active: &mut Vec<Hold>,
    name: &str,
    at: u32,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
) {
    let mut kept = Vec::new();
    for mut hold in active.drain(..) {
        if hold.names.iter().any(|alias| alias == name) {
            hold.end = at;
            emit(&hold, owner, out);
        } else {
            kept.push(hold);
        }
    }
    *active = kept;
}

pub(super) fn flush(
    active: &mut [Hold],
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
) {
    for hold in active {
        emit(hold, owner, out);
        hold.start = hold.end;
    }
}

pub(super) fn clone_at(holds: &[Hold], at: u32) -> Vec<Hold> {
    holds
        .iter()
        .cloned()
        .map(|mut hold| {
            hold.start = at;
            hold.end = at;
            hold
        })
        .collect()
}

pub(super) fn reset_at(mut holds: Vec<Hold>, at: u32) -> Vec<Hold> {
    for hold in &mut holds {
        hold.start = at;
        hold.end = at;
    }
    holds
}

pub(super) fn union_holds(left: Vec<Hold>, right: Vec<Hold>, at: u32) -> Vec<Hold> {
    union_keyed(left, right, at, None)
}

// A release after the join must identify this checkout on every path still
// holding it. Names live in only one arm of a correlated conditional join
// survive as conditional aliases instead of being forgotten.
pub(super) fn union_keyed(
    left: Vec<Hold>,
    right: Vec<Hold>,
    at: u32,
    branch: Option<(&str, bool)>,
) -> Vec<Hold> {
    let mut out = left;
    for hold in right {
        if let Some(prev) = out
            .iter_mut()
            .find(|prev| prev.connect_call_start == hold.connect_call_start)
        {
            match branch {
                Some((key, consequent_positive)) => {
                    let right_names = hold.names.clone();
                    merge_branch(prev, &hold, key, consequent_positive);
                    prev.names.retain(|name| right_names.contains(name));
                }
                None => {
                    merge_plain(prev, &hold);
                    prev.names.retain(|name| hold.names.contains(name));
                }
            }
            continue;
        }
        out.push(hold);
    }
    reset_at(out, at)
}

fn emit(hold: &Hold, owner: Option<CallableId>, out: &mut Vec<HeldClientCheckout>) {
    if hold.end <= hold.start {
        return;
    }
    // Conditional aliases are not release proof: on the path where their
    // predicate does not hold they can name a different value entirely.
    // Only resolve_arm promotes one into the definite names, inside the arm
    // of a matching later conditional.
    out.push(HeldClientCheckout {
        owner,
        client_names: hold.names.clone(),
        client_scopes: Vec::new(),
        hidden_names: hold.hidden.clone(),
        hidden_scopes: Vec::new(),
        connect_call_start: hold.connect_call_start,
        connect_call_end: hold.connect_call_end,
        hold_start: hold.start,
        hold_end: hold.end,
    });
}

// A live client is truthy. Exclude its checkout only from the arm where
// that binding must be falsy, including on the replay of a lazy checkout.
pub(super) fn narrow_checkout(
    test: &oxc_ast::ast::Expression<'_>,
    consequent: &mut Vec<Hold>,
    alternate: &mut Vec<Hold>,
) {
    use crate::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::Expression;
    use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
    if let Expression::BinaryExpression(binary) = unwrap_ts_wrappers(test) {
        fn nullish(expr: &Expression<'_>) -> bool {
            matches!(unwrap_ts_wrappers(expr), Expression::NullLiteral(_))
                || matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id) if id.name == "undefined")
        }
        fn identifier<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
            match unwrap_ts_wrappers(expr) {
                Expression::Identifier(id) if !nullish(expr) => Some(id.name.as_str()),
                _ => None,
            }
        }
        let name = identifier(&binary.left)
            .filter(|_| nullish(&binary.right))
            .or_else(|| identifier(&binary.right).filter(|_| nullish(&binary.left)));
        let equal = matches!(
            binary.operator,
            BinaryOperator::Equality | BinaryOperator::StrictEquality
        );
        let unequal = matches!(
            binary.operator,
            BinaryOperator::Inequality | BinaryOperator::StrictInequality
        );
        if let Some(name) = name.filter(|_| equal || unequal) {
            let nullish_branch = if equal { consequent } else { alternate };
            nullish_branch.retain(|hold| !hold.names.iter().any(|held| held == name));
        }
    } else {
        let (expr, falsy) = match unwrap_ts_wrappers(test) {
            Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
                (unwrap_ts_wrappers(&expr.argument), consequent)
            }
            expr => (expr, alternate),
        };
        if let Expression::Identifier(id) = expr {
            falsy.retain(|hold| !hold.names.iter().any(|name| name == id.name.as_str()));
        }
    }
}

pub(super) fn initialized_guard_read(test: &oxc_ast::ast::Expression<'_>, active: &[Hold]) -> bool {
    use crate::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::Expression;
    use oxc_syntax::operator::UnaryOperator;
    let mut expr = unwrap_ts_wrappers(test);
    while let Expression::UnaryExpression(unary) = expr {
        if unary.operator != UnaryOperator::LogicalNot {
            return false;
        }
        expr = unwrap_ts_wrappers(&unary.argument);
    }
    matches!(expr, Expression::Identifier(id) if active
        .iter()
        .any(|hold| hold.names.iter().any(|name| name == id.name.as_str())))
}
