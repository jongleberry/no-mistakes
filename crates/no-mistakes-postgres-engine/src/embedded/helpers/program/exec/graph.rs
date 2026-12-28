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
