use super::super::{input::Operand, key_proofs, lateral, using, Bindings};
use sqlparser::ast::Expr;
use std::ops::Range;

impl Bindings<'_> {
    pub(super) fn record_join_on(
        &mut self,
        predicate: &Expr,
        operand: &Operand,
        inputs: Range<usize>,
        constrained: Range<usize>,
        track_match: bool,
    ) -> lateral::RowDependencies {
        let mut prefix = self.scope.snapshot();
        using::append_outputs(&mut prefix.merged_using, operand.merged_using.clone());
        prefix
            .merged_value_dependencies
            .extend(operand.merged_value_dependencies.clone());
        key_proofs::record_predicate(
            &prefix,
            self.outer,
            predicate,
            inputs,
            constrained,
            self.candidates,
            self.id_refs,
        );
        let dependencies = if track_match {
            lateral::match_dependencies(
                predicate,
                &prefix,
                &self.lateral_ancestors,
                self.outer,
                self.is_cte,
            )
        } else {
            lateral::RowDependencies::default()
        };
        self.scope
            .predicates
            .insert(std::ptr::from_ref(predicate), prefix);
        dependencies
    }
}

pub(super) fn selects_rows(join: &sqlparser::ast::JoinOperator) -> bool {
    use sqlparser::ast::{JoinConstraint, JoinOperator};
    match join {
        JoinOperator::CrossJoin(JoinConstraint::None) => false,
        JoinOperator::Join(JoinConstraint::On(predicate))
        | JoinOperator::Inner(JoinConstraint::On(predicate)) => {
            crate::statements::keyed_lookups::conditions::literal_condition(predicate) != Some(true)
        }
        _ => true,
    }
}
