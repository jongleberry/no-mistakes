//! Finite original-AST heads; unknown or transaction-boundary heads abstain.
use super::syntax::{bounded_head, Head};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ConditionalExpression, Expression};

// The former depth-eight limit could visit 255 conditional nodes. Keep that
// work bound while admitting long finite chains without recursive descent.
const MAX_CONDITIONAL_NODES: usize = 255;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    None,
    OpaqueAppend,
    Other,
}

pub fn head<'a>(branch: &'a ConditionalExpression<'a>, depth: u8, transform: Transform) -> Head {
    if depth == 0 {
        return Head::Unproven;
    }
    let left = unwrap_ts_wrappers(&branch.consequent);
    let right = unwrap_ts_wrappers(&branch.alternate);
    if !matches!(left, Expression::ConditionalExpression(_))
        && !matches!(right, Expression::ConditionalExpression(_))
    {
        return apply_transform(
            join(
                bounded_head(left, depth - 1),
                bounded_head(right, depth - 1),
            ),
            transform,
        );
    }
    let mut remaining = MAX_CONDITIONAL_NODES - 1;
    let mut pending = vec![right, left];
    let mut result = Head::Literal;
    while let Some(expression) = pending.pop() {
        let expression = unwrap_ts_wrappers(expression);
        if let Expression::ConditionalExpression(branch) = expression {
            if remaining == 0 {
                return Head::Unproven;
            }
            remaining -= 1;
            pending.push(&branch.alternate);
            pending.push(&branch.consequent);
        } else {
            // Leaf classification retains transformation and tag lifetime rules.
            // A conditional hidden under concatenation/append still abstains.
            result = join(result, bounded_head(expression, depth - 1));
            if matches!(result, Head::Unproven) {
                return result;
            }
        }
    }
    apply_transform(result, transform)
}

fn apply_transform(head: Head, transform: Transform) -> Head {
    match transform {
        Transform::None => head,
        Transform::OpaqueAppend
            if matches!(head, Head::Tag | Head::AppendTag | Head::AppendPrefixTag) =>
        {
            Head::AppendPrefixTag
        }
        _ => Head::Unproven,
    }
}

fn join(left: Head, right: Head) -> Head {
    fn rank(head: Head) -> Option<u8> {
        match head {
            Head::Literal => Some(0),
            Head::Tag => Some(1),
            Head::AppendTag => Some(2),
            Head::AppendPrefixTag => Some(3),
            _ => None,
        }
    }
    match rank(left)
        .zip(rank(right))
        .map(|(left, right)| left.max(right))
    {
        Some(0) => Head::Literal,
        Some(1) => Head::Tag,
        Some(2) => Head::AppendTag,
        Some(3) => Head::AppendPrefixTag,
        _ => Head::Unproven,
    }
}
