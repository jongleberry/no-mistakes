mod derived;
mod nested;
mod prefix;

use super::{key, Candidate};
use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
pub(super) use nested::JoinOutput;
pub(super) use prefix::{PhysicalInput, Scope};
use sqlparser::ast::{Expr, JoinConstraint, Select, Spanned, TableFactor, TableWithJoins};

pub(super) fn collect_bindings(
    select: &Select,
    scalar: bool,
    is_cte: impl Fn(&str) -> bool,
    candidates: &mut Vec<Candidate>,
    id_refs: &mut FxHashSet<*const Expr>,
) -> Scope {
    let mut bindings = Bindings::new(&is_cte, candidates, id_refs);
    for root in &select.from {
        let sole_input = select.from.len() == 1 && root.joins.is_empty();
        bindings.join_chain(
            root,
            scalar || !sole_input,
            sole_input,
            select.selection.as_ref(),
        );
    }
    let mut scope = bindings.finish();
    scope.output_aliases.extend(
        select
            .projection
            .iter()
            .filter_map(super::query_frame::output_label),
    );
    scope
}

pub(super) struct Bindings<'a> {
    is_cte: &'a dyn Fn(&str) -> bool,
    candidates: &'a mut Vec<Candidate>,
    id_refs: &'a mut FxHashSet<*const Expr>,
    enclosing_on: Vec<&'a Expr>,
    scope: Scope,
}

impl<'a> Bindings<'a> {
    pub(super) fn new(
        is_cte: &'a dyn Fn(&str) -> bool,
        candidates: &'a mut Vec<Candidate>,
        id_refs: &'a mut FxHashSet<*const Expr>,
    ) -> Self {
        Self {
            is_cte,
            candidates,
            id_refs,
            enclosing_on: Vec::new(),
            scope: Scope::default(),
        }
    }

    pub(super) fn finish(self) -> Scope {
        self.scope
    }

    pub(super) fn join_chain(
        &mut self,
        table: &'a TableWithJoins,
        scalar: bool,
        sole_input: bool,
        selection: Option<&Expr>,
    ) {
        let first_constraint = table
            .joins
            .first()
            .and_then(|join| super::super::join::join_constraint(&join.join_operator));
        let selection = selection.map(|expr| (expr, sole_input));
        self.register(
            &table.relation,
            scalar || !table.joins.is_empty(),
            first_constraint,
            selection,
        );
        for join in &table.joins {
            let constraint = super::super::join::join_constraint(&join.join_operator);
            self.register(
                &join.relation,
                true,
                constraint,
                selection.map(|(expr, _)| (expr, false)),
            );
        }
    }

    pub(super) fn register(
        &mut self,
        factor: &'a TableFactor,
        candidate: bool,
        constraint: Option<&'a JoinConstraint>,
        selection: Option<(&Expr, bool)>,
    ) {
        if matches!(
            factor,
            TableFactor::Derived { lateral: true, .. }
                | TableFactor::NestedJoin { alias: Some(_), .. }
        ) {
            self.scope.save_prefix(factor);
        }
        let name = match factor {
            TableFactor::Table {
                name, args: None, ..
            } => Some(name),
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                self.register_nested(
                    factor,
                    table_with_joins,
                    alias.as_ref(),
                    candidate,
                    constraint,
                    selection,
                );
                return;
            }
            _ => None,
        };
        self.scope.inputs += 1;
        if let Some(columns) = derived::columns(factor) {
            self.scope.known_inputs += 1;
            self.scope.known_columns.extend(columns);
        }
        let alias = super::super::table::factor_alias(factor);
        let Some(qualifier) = super::super::table::factor_qualifier(factor) else {
            return;
        };
        let physical = name.filter(|name| {
            !(name.0.len() == 1
                && name.0[0]
                    .as_ident()
                    .is_some_and(|ident| (self.is_cte)(&ident_key(ident))))
        });
        let index = physical.filter(|_| candidate).map(|name| {
            let relation = object_name_identity(name);
            let at = name.span().start;
            let qualifiers = key::relation_qualifiers(name, alias, &qualifier);
            let key_proof = key::proof(
                constraint,
                &self.enclosing_on,
                selection,
                &qualifiers,
                self.id_refs,
            );
            let index = self.candidates.len();
            let mut candidate = Candidate::unembedded(relation, at);
            candidate.key_proof = key_proof;
            candidate.other_use =
                key::using_columns(constraint).any(|name| object_name_identity(name) != "id");
            candidate.column_aliases = alias
                .into_iter()
                .flat_map(|alias| &alias.columns)
                .map(|column| ident_key(&column.name))
                .collect();
            self.candidates.push(candidate);
            self.scope.candidates.push(index);
            index
        });
        if let Some(name) = physical {
            self.scope.physical_inputs.push(PhysicalInput {
                candidate: index,
                relation: object_name_identity(name),
                renamed: alias.is_some_and(|alias| !alias.columns.is_empty()),
            });
        }
        self.scope
            .bindings
            .insert(relation_part_key(&qualifier), index);
        if alias.is_none() {
            if let Some(name) = name.filter(|name| name.0.len() > 1) {
                self.scope
                    .bindings
                    .insert(object_name_identity(name), index);
            }
        }
    }
}
