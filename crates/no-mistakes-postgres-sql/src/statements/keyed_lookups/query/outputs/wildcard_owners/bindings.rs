use super::{local_relation_key, LocalScope};
use crate::fx::FxHashSet;
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::table::{derived_columns, factor_alias, factor_qualifier};
use sqlparser::ast::{JoinConstraint, TableFactor, TableWithJoins};

#[derive(Clone, Default)]
pub(super) struct Inputs {
    pub(super) qualifiers: FxHashSet<String>,
    pub(super) columns: FxHashSet<String>,
    pub(super) unknown_columns: bool,
}

impl Inputs {
    fn extend(&mut self, other: Self) {
        self.qualifiers.extend(other.qualifiers);
        self.columns.extend(other.columns);
        self.unknown_columns |= other.unknown_columns;
    }

    fn with(&self, other: &Self) -> Self {
        let mut combined = self.clone();
        combined.qualifiers.extend(other.qualifiers.iter().cloned());
        combined.columns.extend(other.columns.iter().cloned());
        combined.unknown_columns |= other.unknown_columns;
        combined
    }
}

impl LocalScope {
    pub(super) fn register_chain(&mut self, chain: &TableWithJoins) {
        let preceding = std::mem::take(&mut self.inputs);
        let current = self.join_inputs(chain, &preceding);
        self.inputs = preceding;
        self.inputs.extend(current);
    }

    fn join_inputs(&mut self, chain: &TableWithJoins, preceding: &Inputs) -> Inputs {
        let mut current = Inputs::default();
        self.register_factor(&chain.relation, preceding, &mut current);
        for join in &chain.joins {
            self.register_factor(&join.relation, preceding, &mut current);
            match crate::statements::keyed_lookups::join::join_constraint(&join.join_operator) {
                Some(JoinConstraint::UsingAlias(_, alias)) => {
                    current
                        .qualifiers
                        .insert(relation_part_key(&ident_key(alias)));
                }
                Some(JoinConstraint::On(predicate)) => {
                    self.predicates
                        .insert(std::ptr::from_ref(predicate), current.clone());
                }
                _ => {}
            }
        }
        current
    }

    fn register_factor(&mut self, factor: &TableFactor, preceding: &Inputs, current: &mut Inputs) {
        if matches!(
            factor,
            TableFactor::Derived { lateral: true, .. }
                | TableFactor::NestedJoin { alias: Some(_), .. }
                | TableFactor::Table { args: Some(_), .. }
                | TableFactor::TableFunction { .. }
                | TableFactor::Function { .. }
                | TableFactor::UNNEST { .. }
                | TableFactor::XmlTable { .. }
                | TableFactor::JsonTable { .. }
        ) {
            self.prefixes
                .insert(std::ptr::from_ref(factor), preceding.with(current));
        }
        if let TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } = factor
        {
            current.extend(self.join_inputs(table_with_joins, &preceding.with(current)));
            return;
        }
        if let Some(columns) = derived_columns(factor) {
            current.columns.extend(columns);
        } else {
            current.unknown_columns = true;
            if let Some(alias) = factor_alias(factor) {
                current
                    .columns
                    .extend(alias.columns.iter().map(|column| ident_key(&column.name)));
            }
        }
        if let TableFactor::Table {
            name, alias: None, ..
        }
        | TableFactor::Function {
            name, alias: None, ..
        } = factor
        {
            current.qualifiers.insert(local_relation_key(name));
        }
        if let Some(qualifier) = factor_qualifier(factor) {
            current.qualifiers.insert(relation_part_key(&qualifier));
        }
    }
}
