use super::super::{bindings::JoinOutput, Candidate};
use super::Audit;
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::{AccessExpr, Expr, Ident};

impl Audit {
    pub(in crate::statements::keyed_lookups::view_uses) fn inspect_field_access(
        &mut self,
        root: &Expr,
        access_chain: &[AccessExpr],
    ) {
        let mut prefix = match root {
            Expr::Identifier(name) => vec![name.clone()],
            Expr::CompoundIdentifier(parts) => parts.clone(),
            _ => Vec::new(),
        };
        if !prefix.is_empty() {
            for access in access_chain {
                let AccessExpr::Dot(Expr::Identifier(field)) = access else {
                    break;
                };
                prefix.push(field.clone());
            }
        }
        if prefix.len() > 1 {
            self.inspect_qualified_identifier(&prefix);
            self.row_refs.insert(std::ptr::from_ref(root));
        }
        self.row_refs
            .extend(access_chain.iter().filter_map(|access| match access {
                AccessExpr::Dot(name @ Expr::Identifier(_)) => Some(std::ptr::from_ref(name)),
                _ => None,
            }));
    }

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
        let column = ident_key(column);
        if let Some(output) = scope.join_outputs.get(&qualifier) {
            record_output_column(output, &column, &mut self.candidates);
        }
        if let Some(sources) = scope
            .using_aliases
            .get(&qualifier)
            .and_then(|alias| alias.get(&column))
        {
            record_using_read(&column, sources, &mut self.candidates);
        }
    }
}

pub(super) fn record_using_read(
    column: &str,
    sources: &[super::super::bindings::UsingSource],
    candidates: &mut [Candidate],
) {
    for source in sources {
        let candidate = &mut candidates[source.index];
        if source.is_sole() {
            candidate.other_use = true;
        } else {
            super::bare::add_column_read(candidate, source.read(column));
        }
    }
}

pub(in super::super) fn record_output_column(
    output: &JoinOutput,
    column: &str,
    candidates: &mut [Candidate],
) {
    if let Some(sources) = output.merged_using.get(column) {
        record_using_read(column, sources, candidates);
        return;
    }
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
