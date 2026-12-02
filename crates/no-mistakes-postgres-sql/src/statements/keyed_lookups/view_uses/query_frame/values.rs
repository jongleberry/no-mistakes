use super::super::refs::{row_candidates, using_column_reads};
use super::super::{
    refs::bare::{bare_read, visible_candidates},
    Audit, Scope,
};
use crate::idents::{relation_part_key, relation_suffix_key, unwrap_expr};
use crate::statement_facts::{SqlViewValuesSortRead, SqlViewValuesWidth};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::query::values_column_ordinal;
use sqlparser::ast::{Expr, Values};
use std::sync::Arc;

pub(super) fn width(values: &Values, scopes: &[Scope]) -> SqlViewValuesWidth {
    let mut width = SqlViewValuesWidth::default();
    for expr in values.rows.first().into_iter().flat_map(|row| row.iter()) {
        match unwrap_expr(expr) {
            Expr::QualifiedWildcard(name, _) => {
                let wildcard = wildcard_width(&local_relation_key(name), scopes);
                width.known += wildcard.known;
                width.unknown |= wildcard.unknown;
                width.relations.extend(wildcard.relations);
            }
            Expr::Wildcard(_) => width.unknown = true,
            _ => width.known += 1,
        }
    }
    width
}

fn wildcard_width(key: &str, scopes: &[Scope]) -> SqlViewValuesWidth {
    let short = relation_suffix_key(key);
    let Some(scope) = scopes.iter().rev().find(|scope| {
        scope.bindings.contains_key(key)
            || short != key
                && scope
                    .physical_inputs
                    .iter()
                    .any(|input| input.unqualified && input.relation == short)
    }) else {
        return SqlViewValuesWidth {
            unknown: true,
            ..SqlViewValuesWidth::default()
        };
    };
    if let Some(columns) = scope.derived_columns.get(key) {
        return SqlViewValuesWidth {
            known: columns.len(),
            ..SqlViewValuesWidth::default()
        };
    }
    if let Some(columns) = scope.using_aliases.get(key) {
        return SqlViewValuesWidth {
            known: columns.len(),
            ..SqlViewValuesWidth::default()
        };
    }
    if let Some(join) = scope.join_outputs.get(key) {
        return join.values_width.clone();
    }
    let physical = scope
        .physical_inputs
        .iter()
        .find(|input| input.matches_qualifier(key));
    let relation = physical.map(|input| input.relation.clone()).or_else(|| {
        scope
            .physical_inputs
            .iter()
            .any(|input| short != key && input.unqualified && input.relation == short)
            .then(|| key.to_owned())
    });
    SqlViewValuesWidth {
        unknown: relation.is_none(),
        relations: relation.into_iter().collect(),
        ..SqlViewValuesWidth::default()
    }
}

impl Audit {
    pub(in super::super) fn inspect_values_sort(&mut self, name: &str, expr: *const Expr) -> bool {
        let Some(query) = self
            .queries
            .last()
            .filter(|query| query.sort_names.contains(&expr))
        else {
            return false;
        };
        let Some(width) = &query.values_width else {
            return false;
        };
        let Some(ordinal) = values_column_ordinal(name) else {
            return false;
        };
        if ordinal <= width.known {
            return true;
        }
        if !width.unknown && width.relations.is_empty() {
            return false;
        }
        let qualifier = relation_part_key(name);
        let row_scope = self
            .selects
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(&qualifier));
        for index in self.selects.iter().flat_map(visible_candidates) {
            let read = SqlViewValuesSortRead {
                binding: bare_read(&self.selects, index, name.to_owned()),
                ordinal,
                width: Arc::clone(width),
                whole_row: row_scope.is_some_and(|scope| {
                    !scope.using_aliases.contains_key(&qualifier)
                        && row_candidates(scope, &qualifier).any(|candidate| candidate == index)
                }),
                using_columns: row_scope
                    .into_iter()
                    .flat_map(|scope| using_column_reads(scope, &qualifier, index))
                    .collect(),
            };
            let reads = &mut self.candidates[index].values_sort_reads;
            if !reads.contains(&read) {
                reads.push(read);
            }
        }
        true
    }
}
