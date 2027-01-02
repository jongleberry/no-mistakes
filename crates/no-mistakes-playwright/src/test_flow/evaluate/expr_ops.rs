use super::helpers::HelperValue;
use crate::test_flow::BinaryOp;
use std::sync::Arc;

mod chain;
pub(super) use chain::{eval_chain_computed_value, is_missing_plain_field, Execution};

pub(super) const BINARY_HOOK: &str =
    "could not prove binary operands are primitives without conversion hooks";
pub(super) const COND_EFFECT: &str =
    "could not follow a navigation or assertion inside a conditional expression";
pub(super) const COND_ACTION: &str =
    "could not establish whether a user action inside a conditional expression runs";
pub(super) const COND_VALUE: &str =
    "could not resolve a consistent value from a conditional expression";
pub(super) const LOGICAL_EFFECT: &str = "could not follow effects inside a logical expression";
pub(super) const KEY_HOOK: &str =
    "could not prove the computed property key is a primitive without conversion hooks";
pub(super) const COMPUTED_ERR: &str = "could not resolve a computed member expression";
pub(super) const ABSENT_MEMBER: &str = "could not resolve a member of an absent value";
pub(super) const OPTIONAL_ERR: &str = "could not lower an optional chaining expression";
pub(super) const OPTIONAL_CONTAINER: &str =
    "could not resolve an optional member on a container holding a Playwright fixture";

#[derive(Clone)]
pub(super) enum Prim {
    Text(Arc<str>),
    Number(f64),
    Boolean(bool),
    Absent,
}

impl Prim {
    pub(super) fn key_string(&self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text.to_string()),
            Self::Number(num) if num.is_finite() => {
                if *num == 0.0 {
                    Some("0".to_string())
                } else {
                    Some(num.to_string())
                }
            }
            Self::Boolean(b) => Some(b.to_string()),
            Self::Number(_) | Self::Absent => None,
        }
    }
}

pub(super) enum BinResult {
    Text(Arc<str>),
    Boolean(bool),
    Other,
}

pub(super) fn eval_binary(
    op: BinaryOp,
    left: Option<Prim>,
    right: Option<Prim>,
) -> Result<BinResult, &'static str> {
    match op {
        BinaryOp::StrictEq | BinaryOp::StrictNeq => {
            let eq = match (left, right) {
                (Some(Prim::Text(a)), Some(Prim::Text(b))) => a == b,
                (Some(Prim::Number(a)), Some(Prim::Number(b))) => a == b,
                (Some(Prim::Boolean(a)), Some(Prim::Boolean(b))) => a == b,
                (Some(Prim::Absent), Some(Prim::Absent)) => true,
                (Some(_), Some(_)) => false,
                _ => return Ok(BinResult::Other),
            };
            Ok(BinResult::Boolean(if op == BinaryOp::StrictEq {
                eq
            } else {
                !eq
            }))
        }
        BinaryOp::Add => match (left, right) {
            (Some(Prim::Text(a)), Some(Prim::Text(b))) => {
                Ok(BinResult::Text(format!("{a}{b}").into()))
            }
            (Some(_), Some(_)) => Ok(BinResult::Other),
            _ => Err(BINARY_HOOK),
        },
        BinaryOp::Coercing => match (left, right) {
            (Some(_), Some(_)) => Ok(BinResult::Other),
            _ => Err(BINARY_HOOK),
        },
    }
}

pub(super) trait ExprValue: HelperValue {
    fn as_prim(&self) -> Option<Prim>;
    fn is_plain_branch(&self) -> bool;
    fn merge_plain_extra(&self, _other: &Self) -> Option<Self> {
        None
    }
}

macro_rules! impl_expr_value {
    ($ty:ty $(, extra: $extra:pat, merge: $merge:expr)?) => {
        impl $crate::test_flow::evaluate::expr_ops::ExprValue for $ty {
            fn as_prim(&self) -> Option<$crate::test_flow::evaluate::expr_ops::Prim> {
                match self {
                    Self::Text(text) => Some($crate::test_flow::evaluate::expr_ops::Prim::Text(text.clone())),
                    Self::Number(num) => Some($crate::test_flow::evaluate::expr_ops::Prim::Number(*num)),
                    Self::Boolean(b) => Some($crate::test_flow::evaluate::expr_ops::Prim::Boolean(*b)),
                    Self::Absent => Some($crate::test_flow::evaluate::expr_ops::Prim::Absent),
                    _ => None,
                }
            }

            fn is_plain_branch(&self) -> bool {
                matches!(
                    self,
                    Self::Other
                        | Self::Absent
                        | Self::Text(_)
                        | Self::Number(_)
                        | Self::Boolean(_)
                        | Self::Callback($crate::test_flow::CallbackKind::Safe)
                        $(| $extra)?
                )
            }

            $(
                fn merge_plain_extra(&self, other: &Self) -> Option<Self> {
                    ($merge)(self, other)
                }
            )?
        }
    };
}
pub(super) use impl_expr_value;

pub(super) fn from_prim<T: HelperValue>(prim: Prim) -> T {
    match prim {
        Prim::Text(text) => T::text(text),
        Prim::Number(num) => T::number(num),
        Prim::Boolean(b) => T::boolean(b),
        Prim::Absent => T::absent(),
    }
}

pub(super) fn merge_branch<T: ExprValue>(left: T, right: T) -> Result<T, &'static str> {
    if !left.is_plain_branch() || !right.is_plain_branch() {
        return Err(COND_VALUE);
    }
    if let (Some(lp), Some(rp)) = (left.as_prim(), right.as_prim()) {
        return Ok(merge_prim(lp, rp).map_or_else(T::unknown, from_prim));
    }
    Ok(left.merge_plain_extra(&right).unwrap_or_else(T::unknown))
}

pub(super) fn eval_binary_value<T: ExprValue>(
    op: BinaryOp,
    left: &T,
    right: &T,
) -> Result<T, &'static str> {
    Ok(match eval_binary(op, left.as_prim(), right.as_prim())? {
        BinResult::Text(text) => T::text(text),
        BinResult::Boolean(b) => T::boolean(b),
        BinResult::Other => T::unknown(),
    })
}

pub(super) fn eval_unary_value<T: ExprValue>(negate: bool, value: &T) -> T {
    match (negate, value.as_prim()) {
        (true, Some(Prim::Boolean(b))) => T::boolean(!b),
        _ => T::unknown(),
    }
}

pub(super) fn merge_prim(left: Prim, right: Prim) -> Option<Prim> {
    match (left, right) {
        (Prim::Text(a), Prim::Text(b)) if a == b => Some(Prim::Text(a)),
        (Prim::Number(a), Prim::Number(b)) if a == b => Some(Prim::Number(a)),
        (Prim::Boolean(a), Prim::Boolean(b)) if a == b => Some(Prim::Boolean(a)),
        (Prim::Absent, Prim::Absent) => Some(Prim::Absent),
        _ => None,
    }
}
