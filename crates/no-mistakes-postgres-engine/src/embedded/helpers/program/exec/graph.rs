//! Walk each shared value once per query or conversion. A conversion's heap
//! slots belong to its current path, so no memo survives the operation.

use super::val::Val;
use crate::embedded::helpers::dag::{Container, Memo, Node};

impl Container for Val {
    fn node(&self) -> Option<Node> {
        match self {
            Self::Obj(obj) => Some(Node::Object(
                std::sync::Arc::as_ptr(&obj.props).cast(),
                obj.open,
            )),
            Self::Arr(items) => Some(Node::Array(items.as_ptr().cast())),
            _ => None,
        }
    }
}

impl Val {
    /// The predicate can skip a whole container or inspect its children.
    pub(super) fn any(&self, mut test: impl FnMut(&Val) -> Option<bool>) -> bool {
        fn visit(
            value: &Val,
            seen: &mut Memo<bool>,
            test: &mut impl FnMut(&Val) -> Option<bool>,
        ) -> bool {
            value.memo(seen, |seen| {
                if let Some(answer) = test(value) {
                    return answer;
                }
                match value {
                    Val::Obj(obj) => obj.props.iter().any(|(_, child)| visit(child, seen, test)),
                    Val::Arr(items) => items.iter().any(|child| visit(child, seen, test)),
                    _ => false,
                }
            })
        }
        visit(self, &mut Memo::default(), &mut test)
    }
}

use super::super::CallArg;
use crate::embedded::helpers::dag::Pairs;

impl Container for CallArg {
    fn node(&self) -> Option<Node> {
        match self {
            Self::Object(props, open) => Some(Node::Object(props.as_ptr().cast(), *open)),
            _ => None,
        }
    }
}

fn properties<T>(
    left: &[(String, T)],
    right: &[(String, T)],
    mut same: impl FnMut(&T, &T) -> bool,
) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|((key, value), (other, next))| key == other && same(value, next))
}

impl PartialEq for CallArg {
    fn eq(&self, other: &Self) -> bool {
        fn same(left: &CallArg, right: &CallArg, seen: &mut Pairs<bool>) -> bool {
            left.pair(
                right,
                seen,
                || true,
                |seen| match (left, right) {
                    (CallArg::Object(a, open), CallArg::Object(b, other)) => {
                        open == other && properties(a, b, |x, y| same(x, y, seen))
                    }
                    (CallArg::Builder, CallArg::Builder)
                    | (CallArg::NoBuilder, CallArg::NoBuilder)
                    | (CallArg::MayHoldBuilder, CallArg::MayHoldBuilder) => true,
                    _ => false,
                },
            )
        }
        same(self, other, &mut Pairs::default())
    }
}

impl PartialEq for Val {
    fn eq(&self, other: &Self) -> bool {
        self.same(other, &mut Pairs::default())
    }
}

impl Val {
    fn same(&self, other: &Self, seen: &mut Pairs<bool>) -> bool {
        self.pair(
            other,
            seen,
            || true,
            |seen| match (self, other) {
                (Self::Obj(a), Self::Obj(b)) => {
                    a.open == b.open && properties(&a.props, &b.props, |x, y| x.same(y, seen))
                }
                (Self::Arr(a), Self::Arr(b)) => {
                    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.same(y, seen))
                }
                (Self::Str(a), Self::Str(b)) => a == b,
                (Self::Num(a), Self::Num(b)) => a == b,
                (Self::Bool(a), Self::Bool(b)) => a == b,
                (Self::Sql(a), Self::Sql(b)) => a == b,
                (Self::Hidden(a), Self::Hidden(b)) => a == b,
                (Self::Null, Self::Null)
                | (Self::Undef, Self::Undef)
                | (Self::Unknown, Self::Unknown)
                | (Self::Plain, Self::Plain)
                | (Self::Scalar, Self::Scalar)
                | (Self::ScalarArray, Self::ScalarArray)
                | (Self::TypeName, Self::TypeName)
                | (Self::Free, Self::Free) => true,
                (Self::Typed(left), Self::Typed(right)) => left == right,
                _ => false,
            },
        )
    }
}

#[cfg(test)]
mod tests;
