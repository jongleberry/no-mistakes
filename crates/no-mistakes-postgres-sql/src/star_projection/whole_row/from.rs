use super::WholeRowUses;
use crate::erased_visit::VisitErased;
use sqlparser::ast::{JoinConstraint, JoinOperator, TableFactor, TableWithJoins};

impl WholeRowUses {
    pub(super) fn visit_from(&mut self, from: &[TableWithJoins], whole: bool) {
        for table in from {
            // Each NATURAL join reads the accumulated left input and its own right input.
            let last_natural = table
                .joins
                .iter()
                .rposition(|join| is_natural(&join.join_operator));
            self.visit_factor(&table.relation, whole || last_natural.is_some());
            for (index, join) in table.joins.iter().enumerate() {
                self.visit_factor(
                    &join.relation,
                    whole || last_natural.is_some_and(|last| index <= last),
                );
                let _ = join.join_operator.visit_erased(self);
            }
        }
    }

    fn visit_factor(&mut self, factor: &TableFactor, whole: bool) {
        if whole {
            self.natural_operands.insert(factor);
        }
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = factor
        {
            self.visit_from(std::slice::from_ref(table_with_joins), whole);
        } else if !matches!(factor, TableFactor::Derived { lateral: false, .. }) {
            let _ = factor.visit_erased(self);
        }
    }
}

fn is_natural(op: &JoinOperator) -> bool {
    use JoinOperator::{FullOuter, Inner, Join, Left, LeftOuter, Right, RightOuter};
    matches!(
        op,
        Join(JoinConstraint::Natural)
            | Inner(JoinConstraint::Natural)
            | Left(JoinConstraint::Natural)
            | LeftOuter(JoinConstraint::Natural)
            | Right(JoinConstraint::Natural)
            | RightOuter(JoinConstraint::Natural)
            | FullOuter(JoinConstraint::Natural)
    )
}
