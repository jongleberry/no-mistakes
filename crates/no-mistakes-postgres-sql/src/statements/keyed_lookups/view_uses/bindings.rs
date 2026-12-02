mod derived;
mod group_aliases;
mod key_proofs;
mod lateral;
mod natural;
mod nested;
mod prefix;
mod using;

use super::{key, Candidate};
use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
pub(super) use nested::JoinOutput;
pub(super) use prefix::{PhysicalInput, Scope};
use sqlparser::ast::{Distinct, Expr, Select, Spanned, TableFactor};
pub(super) use using::UsingSource;

pub(super) fn collect_bindings(
    select: &Select,
    scalar: bool,
    is_cte: impl Fn(&str) -> bool,
    outer: &[Scope],
    candidates: &mut Vec<Candidate>,
    id_refs: &mut FxHashSet<*const Expr>,
) -> Scope {
    let mut bindings = Bindings::new(&is_cte, outer, candidates, id_refs);
    for root in &select.from {
        let sole_input = select.from.len() == 1 && root.joins.is_empty();
        bindings.join_root(root, scalar || !sole_input);
    }
    let mut scope = bindings.finish(select.selection.as_ref());
    scope.collect_output_labels(&select.projection);
    if let Some(Distinct::On(expressions)) = &select.distinct {
        scope.distinct_names.extend(
            expressions
                .iter()
                .map(crate::idents::unwrap_expr)
                .filter(|expr| matches!(expr, Expr::Identifier(_)))
                .map(std::ptr::from_ref),
        );
    }
    group_aliases::collect(&select.group_by, &mut scope);
    scope
}

pub(super) struct Bindings<'a> {
    is_cte: &'a dyn Fn(&str) -> bool,
    outer: &'a [Scope],
    lateral_ancestors: Vec<Scope>,
    candidates: &'a mut Vec<Candidate>,
    id_refs: &'a mut FxHashSet<*const Expr>,
    scope: Scope,
    finished_roots: Scope,
}

impl<'a> Bindings<'a> {
    pub(super) fn new(
        is_cte: &'a dyn Fn(&str) -> bool,
        outer: &'a [Scope],
        candidates: &'a mut Vec<Candidate>,
        id_refs: &'a mut FxHashSet<*const Expr>,
    ) -> Self {
        Self {
            is_cte,
            outer,
            lateral_ancestors: Vec::new(),
            candidates,
            id_refs,
            scope: Scope::default(),
            finished_roots: Scope::default(),
        }
    }

    pub(super) fn finish(mut self, selection: Option<&Expr>) -> Scope {
        self.finished_roots.merge(self.scope);
        if let Some(predicate) = selection {
            let scope = &self.finished_roots;
            key_proofs::record_predicate(
                scope,
                self.outer,
                predicate,
                0..self.candidates.len(),
                0..self.candidates.len(),
                self.candidates,
                self.id_refs,
            );
        }
        self.finished_roots
    }

    pub(super) fn join_root(&mut self, root: &'a sqlparser::ast::TableWithJoins, candidate: bool) {
        self.join_chain(root, candidate);
        self.finished_roots.merge(std::mem::take(&mut self.scope));
    }

    pub(super) fn register_root(&mut self, factor: &'a TableFactor, candidate: bool) {
        let merged = self.register(factor, candidate);
        self.scope.merged_using.extend(merged);
    }

    fn register(&mut self, factor: &'a TableFactor, candidate: bool) -> using::UsingSources {
        let lateral = matches!(
            factor,
            TableFactor::Derived { lateral: true, .. }
                | TableFactor::Table { args: Some(_), .. }
                | TableFactor::TableFunction { .. }
                | TableFactor::Function { .. }
                | TableFactor::UNNEST { .. }
                | TableFactor::XmlTable { .. }
                | TableFactor::JsonTable { .. }
        );
        if lateral || matches!(factor, TableFactor::NestedJoin { alias: Some(_), .. }) {
            let mut prefix = self.finished_roots.snapshot();
            prefix.merge(self.scope.snapshot());
            self.scope
                .preceding
                .insert(std::ptr::from_ref(factor), prefix);
        }
        let name = match factor {
            TableFactor::Table {
                name, args: None, ..
            } => Some(name),
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                return self.register_nested(factor, table_with_joins, alias.as_ref(), candidate);
            }
            _ => None,
        };
        self.scope.inputs += 1;
        let qualifier =
            super::super::table::factor_qualifier(factor).map(|name| relation_part_key(&name));
        if let Some(columns) = derived::columns(factor) {
            self.scope.known_inputs += 1;
            self.scope.known_columns.extend(columns.iter().cloned());
            if let Some(qualifier) = &qualifier {
                self.scope
                    .derived_columns
                    .insert(qualifier.clone(), columns);
            }
        }
        let alias = super::super::table::factor_alias(factor);
        let Some(qualifier) = qualifier else {
            return using::UsingSources::new();
        };
        if lateral {
            let prefix = &self.scope.preceding[&std::ptr::from_ref(factor)];
            let dependencies = lateral::dependencies(factor, prefix, &self.lateral_ancestors);
            if !dependencies.is_empty() {
                self.scope
                    .lateral_outputs
                    .insert(qualifier.clone(), dependencies);
            }
        }
        let physical = name.filter(|name| {
            !(name.0.len() == 1
                && name.0[0]
                    .as_ident()
                    .is_some_and(|ident| (self.is_cte)(&ident_key(ident))))
        });
        let index = physical.filter(|_| candidate).map(|name| {
            let relation = object_name_identity(name);
            let at = name.span().start;
            let index = self.candidates.len();
            let mut candidate = Candidate::unembedded(relation, at);
            candidate.unaliased = (alias.is_none() && name.0.len() == 1).then(|| qualifier.clone());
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
                qualifier: qualifier.clone(),
                candidate: index,
                relation: object_name_identity(name),
                renamed: alias.is_some_and(|alias| !alias.columns.is_empty()),
            });
        }
        self.scope.bindings.insert(qualifier, index);
        if alias.is_none() {
            if let Some(name) = name.filter(|name| name.0.len() > 1) {
                self.scope
                    .bindings
                    .insert(object_name_identity(name), index);
            }
        }
        using::UsingSources::new()
    }
}
