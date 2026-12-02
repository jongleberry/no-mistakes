use super::Scope;
use crate::fx::FxHashSet;
use sqlparser::ast::JoinOperator;

pub(super) struct NullExtension {
    preceding: FxHashSet<String>,
    left: bool,
    right: bool,
}

impl NullExtension {
    pub(super) fn before_join(scope: &Scope, join: &JoinOperator) -> Option<Self> {
        let (left, right) = match join {
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => (false, true),
            JoinOperator::Right(_) | JoinOperator::RightOuter(_) => (true, false),
            JoinOperator::FullOuter(_) => (true, true),
            _ => return None,
        };
        Some(Self {
            preceding: scope.bindings.keys().cloned().collect(),
            left,
            right,
        })
    }

    pub(super) fn apply(self, scope: &mut Scope) {
        scope.null_extended.extend(
            scope
                .bindings
                .keys()
                .filter(|name| {
                    if self.preceding.contains(*name) {
                        self.left
                    } else {
                        self.right
                    }
                })
                .cloned(),
        );
    }
}

pub(super) fn may_be_null_extended(scope: &Scope, outer: &[Scope], qualifier: &str) -> bool {
    std::iter::once(scope)
        .chain(outer.iter().rev())
        .find(|scope| scope.bindings.contains_key(qualifier))
        .is_some_and(|scope| scope.null_extended.contains(qualifier))
}
