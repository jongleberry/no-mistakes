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
        let column = ident_key(column);
        if output.known_columns.contains(&column) {
            return;
        }
        for &index in &output.candidates {
            let candidate = &mut self.candidates[index];
            if output.renamed {
                candidate.unresolved_column_ownership = true;
            } else if let Err(at) = candidate.unqualified_columns.binary_search(&column) {
                candidate.unqualified_columns.insert(at, column.clone());
            }
        }
    }
}
