use super::{key, Candidate};
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, implicit_output_label, object_name_identity, relation_part_key};
use sqlparser::ast::{
    Expr, JoinConstraint, Select, SelectItem, Spanned, TableFactor, TableWithJoins,
};

#[derive(Default)]
pub(super) struct Scope {
    pub(super) unqualified_columns: std::collections::BTreeSet<String>,
    pub(super) candidates: std::ops::Range<usize>,
    pub(super) bindings: FxHashMap<String, Option<usize>>,
    pub(super) output_aliases: FxHashSet<String>,
    pub(super) inputs: usize,
    pub(super) known_inputs: usize,
    pub(super) known_columns: FxHashSet<String>,
}

impl Scope {
    pub(super) fn sole_candidate(&self) -> Option<usize> {
        (self.inputs == self.known_inputs + 1)
            .then(|| self.bindings.values().flatten().next().copied())
            .flatten()
    }
}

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
        bindings.join_chain(root, scalar, sole_input, select.selection.as_ref());
    }
    let mut scope = bindings.finish();
    scope
        .output_aliases
        .extend(select.projection.iter().filter_map(|item| match item {
            SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
            SelectItem::UnnamedExpr(expr) => implicit_output_label(expr),
            _ => None,
        }));
    scope
}

pub(super) struct Bindings<'a> {
    is_cte: &'a dyn Fn(&str) -> bool,
    candidates: &'a mut Vec<Candidate>,
    id_refs: &'a mut FxHashSet<*const Expr>,
    scope: Scope,
    start: usize,
}

impl<'a> Bindings<'a> {
    pub(super) fn new(
        is_cte: &'a dyn Fn(&str) -> bool,
        candidates: &'a mut Vec<Candidate>,
        id_refs: &'a mut FxHashSet<*const Expr>,
    ) -> Self {
        Self {
            is_cte,
            start: candidates.len(),
            candidates,
            id_refs,
            scope: Scope::default(),
        }
    }

    pub(super) fn finish(mut self) -> Scope {
        self.scope.candidates = self.start..self.candidates.len();
        self.scope
    }

    pub(super) fn join_chain(
        &mut self,
        table: &TableWithJoins,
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
            self.register(&join.relation, true, constraint, None);
        }
    }

    pub(super) fn register(
        &mut self,
        factor: &TableFactor,
        candidate: bool,
        constraint: Option<&JoinConstraint>,
        selection: Option<(&Expr, bool)>,
    ) {
        let name = match factor {
            TableFactor::Table {
                name, args: None, ..
            } => Some(name),
            TableFactor::NestedJoin {
                table_with_joins,
                alias: None,
                ..
            } => {
                self.join_chain(table_with_joins, candidate, false, None);
                return;
            }
            _ => None,
        };
        self.scope.inputs += 1;
        if let Some((width, alias)) = super::super::table::derived_values_shape(factor) {
            self.scope.known_inputs += 1;
            self.scope.known_columns.extend((0..width).map(|index| {
                alias
                    .and_then(|alias| alias.columns.get(index))
                    .map_or_else(
                        || format!("column{}", index + 1),
                        |column| ident_key(&column.name),
                    )
            }));
        }
        let alias = super::super::table::factor_alias(factor);
        let qualifier = alias
            .map(|alias| ident_key(&alias.name))
            .or_else(|| name.and_then(|name| name.0.last()?.as_ident().map(ident_key)));
        let Some(qualifier) = qualifier else {
            return;
        };
        let index = name
            .filter(|name| {
                candidate
                    && !(name.0.len() == 1
                        && name.0[0]
                            .as_ident()
                            .is_some_and(|ident| (self.is_cte)(&ident_key(ident))))
            })
            .map(|name| {
                let relation = object_name_identity(name);
                let at = name.span().start;
                let on = match constraint {
                    Some(JoinConstraint::On(expr)) => Some((expr, false)),
                    _ => None,
                };
                let id_ref = on
                    .or(selection)
                    .and_then(|(expr, sole)| key::id_key(expr, &qualifier, sole));
                if let Some(expr) = id_ref {
                    self.id_refs.insert(std::ptr::from_ref(expr));
                }
                let keyed = id_ref.is_some() || key::using_id(constraint);
                let index = self.candidates.len();
                self.candidates.push(Candidate {
                    relation,
                    keyed,
                    column_aliases: alias
                        .into_iter()
                        .flat_map(|alias| &alias.columns)
                        .map(|column| ident_key(&column.name))
                        .collect(),
                    embedded: false,
                    other_use: false,
                    unqualified_columns: Vec::new(),
                    line: at.line.max(1) as usize,
                    column: at.column.max(1) as usize,
                });
                index
            });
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
