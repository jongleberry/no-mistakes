use super::{
    bare::{self, add_column_read, bare_read, record_bare_row_read, visible_candidates},
    qualified, Audit, Scope,
};
use crate::idents::relation_part_key;
use crate::statement_facts::{SqlBareViewRowRead, SqlUsingViewRowRead};
use sqlparser::ast::Expr;

impl Audit {
    pub(in super::super) fn inspect_bare_identifier(&mut self, name: &str, expr: *const Expr) {
        let is_output_alias = self.queries.last().is_some_and(|query| {
            query.sort_names.contains(&expr)
                && (query.set_output_only
                    || query.wrapped_outputs.contains(name)
                    || query.retained_scope
                        && self
                            .selects
                            .last()
                            .is_some_and(|scope| scope.output_aliases.contains(name)))
        });
        let distinct = self
            .selects
            .last()
            .is_some_and(|scope| scope.distinct_names.contains(&expr));
        let is_distinct_alias = distinct
            && self
                .selects
                .last()
                .is_some_and(|scope| scope.output_aliases.contains(name));
        if is_output_alias || is_distinct_alias || self.inspect_group_alias(name, expr) {
            return;
        }
        let sort = self
            .queries
            .last()
            .is_some_and(|query| query.retained_scope && query.sort_names.contains(&expr));
        if (sort || distinct) && self.record_wildcard_output(name) {
            return;
        }
        let qualifier = relation_part_key(name);
        let alias_position = self
            .selects
            .iter()
            .rposition(|scope| scope.bindings.contains_key(&qualifier));
        for position in (0..self.selects.len()).rev() {
            let scope = &self.selects[position];
            if let Some(sources) = scope
                .merged_using
                .get(name)
                .filter(|sources| !super::super::bindings::catalog_only(sources))
            {
                qualified::record_using_read(name, sources, &mut self.candidates);
                return;
            }
            if scope.known_columns.contains(name) {
                return;
            }
            if let Some(index) = scope.bindings.get(&qualifier).copied() {
                self.record_row_alias(position, name, &qualifier);
                record_peer_reads(&self.selects, name, index, &mut self.candidates);
                return;
            }
            if scope.inputs > scope.known_inputs {
                for output in scope.join_outputs.values() {
                    qualified::record_output_column(output, name, &mut self.candidates);
                }
                if let Some(index) = scope.sole_candidate() {
                    self.candidates[index].other_use = true;
                } else if !scope.candidates.is_empty() {
                    self.selects[position]
                        .unqualified_columns
                        .insert(name.to_owned());
                }
                if let Some(alias_position) =
                    alias_position.filter(|&alias_position| alias_position < position)
                {
                    self.record_row_alias(alias_position, name, &qualifier);
                }
                bare::record_correlated_columns(
                    &self.selects,
                    position,
                    name,
                    &mut self.candidates,
                );
                return;
            }
        }
    }

    fn record_row_alias(&mut self, position: usize, name: &str, qualifier: &str) {
        let scope = &self.selects[position];
        for index in row_candidates(scope, qualifier) {
            record_row_read(
                scope,
                qualifier,
                index,
                bare_read(&self.selects, index, name.to_owned()),
                &mut self.candidates[index],
            );
        }
    }

    fn record_wildcard_output(&mut self, name: &str) -> bool {
        let Some(scope) = self.selects.last() else {
            return false;
        };
        let outputs = &scope.wildcard_relations;
        if outputs.peers.is_empty() && outputs.aliased_peers.is_empty() && !outputs.opaque_peer {
            return false;
        }
        let qualifier = relation_part_key(name);
        let row_scope = self
            .selects
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(&qualifier));
        for index in self.selects.iter().flat_map(visible_candidates) {
            let mut read = bare_read(&self.selects, index, name.to_owned());
            read.scopes.insert(0, outputs.clone());
            if let Some(scope) =
                row_scope.filter(|scope| row_candidates(scope, &qualifier).any(|id| id == index))
            {
                record_row_read(scope, &qualifier, index, read, &mut self.candidates[index]);
            } else {
                add_column_read(&mut self.candidates[index], read);
            }
        }
        true
    }
}

fn record_row_read(
    scope: &Scope,
    qualifier: &str,
    index: usize,
    binding: SqlBareViewRowRead,
    candidate: &mut super::super::Candidate,
) {
    let Some(columns) = scope.using_aliases.get(qualifier) else {
        record_bare_row_read(candidate, binding);
        return;
    };
    for (name, sources) in columns.iter() {
        for source in sources.iter().filter(|source| source.index == index) {
            let read = SqlUsingViewRowRead {
                binding: binding.clone(),
                column: (!source.is_sole()).then(|| source.read(name)),
            };
            if !candidate.using_row_reads.contains(&read) {
                candidate.using_row_reads.push(read);
            }
        }
    }
}

fn row_candidates<'a>(scope: &'a Scope, qualifier: &str) -> impl Iterator<Item = usize> + 'a {
    let direct = scope.bindings.get(qualifier).copied().flatten();
    let joined = scope.join_outputs.get(qualifier);
    let using = scope.using_aliases.get(qualifier);
    direct
        .into_iter()
        .chain(
            joined
                .into_iter()
                .flat_map(|output| output.candidates.iter().copied()),
        )
        .chain(
            using
                .into_iter()
                .flat_map(|columns| columns.values().flatten().map(|source| source.index)),
        )
}

pub(super) fn record_peer_reads(
    scopes: &[Scope],
    name: &str,
    skip: Option<usize>,
    candidates: &mut [super::super::Candidate],
) {
    for index in scopes
        .iter()
        .flat_map(visible_candidates)
        .filter(|index| Some(*index) != skip)
    {
        add_column_read(
            &mut candidates[index],
            bare_read(scopes, index, name.to_owned()),
        );
    }
}
