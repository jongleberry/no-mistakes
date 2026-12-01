use super::super::{bindings::JoinOutput, Candidate};
use super::Audit;
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::Ident;

impl Audit {
    pub(in crate::statements::keyed_lookups::view_uses) fn inspect_qualified_identifier(
        &mut self,
        parts: &[Ident],
    ) {
        let Some((column, qualifiers)) = parts.split_last() else {
            return;
        };
        let qualifier = qualifiers
            .iter()
            .map(|part| relation_part_key(&ident_key(part)))
            .collect::<Vec<_>>()
            .join(".");
        let Some(scope) = self
            .selects
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(&qualifier))
        else {
            return;
        };
        if let Some(index) = scope.bindings[&qualifier] {
            self.candidates[index].other_use = true;
            return;
        }
        let Some(output) = scope.join_outputs.get(&qualifier) else {
            return;
        };
        record_output_column(output, &ident_key(column), &mut self.candidates);
    }
}

pub(in super::super) fn record_output_column(
    output: &JoinOutput,
    column: &str,
    candidates: &mut [Candidate],
) {
    if output.known_columns.contains(column) {
        return;
    }
    for &index in &output.candidates {
        let candidate = &mut candidates[index];
        if output.renamed {
            candidate.unresolved_column_ownership = true;
        } else {
            record_candidate_column(candidate, column);
        }
    }
}

pub(in super::super) fn record_candidate_column(candidate: &mut Candidate, column: &str) {
    if let Err(at) = candidate
        .unqualified_columns
        .binary_search_by(|name| name.as_str().cmp(column))
    {
        candidate.unqualified_columns.insert(at, column.to_owned());
    }
}
