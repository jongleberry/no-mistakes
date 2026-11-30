use super::{key, object_name_identity, Bindings};
use crate::statements::keyed_lookups::view_uses::refs::qualified::{
    record_candidate_column, record_output_column,
};
use sqlparser::ast::JoinConstraint;
use std::ops::Range;

impl Bindings<'_> {
    pub(super) fn record_left_using(
        &mut self,
        left: Range<usize>,
        constraint: Option<&JoinConstraint>,
    ) {
        for column in key::using_columns(constraint)
            .map(object_name_identity)
            .filter(|name| name != "id")
        {
            for &index in self
                .scope
                .candidates
                .iter()
                .filter(|index| left.contains(index))
            {
                record_candidate_column(&mut self.candidates[index], &column);
            }
            for output in self.scope.join_outputs.values().filter(|output| {
                output
                    .candidates
                    .first()
                    .is_some_and(|index| left.contains(index))
            }) {
                record_output_column(output, &column, self.candidates);
            }
        }
    }
}
