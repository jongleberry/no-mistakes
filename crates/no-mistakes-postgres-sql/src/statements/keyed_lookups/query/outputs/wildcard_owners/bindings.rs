use super::{
    catalog::CatalogInput,
    local_relation_key,
    shape::{factor_layout, Layout},
    LocalScope,
};
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::table::factor_qualifier;
use sqlparser::ast::{JoinConstraint, TableFactor, TableWithJoins};

#[derive(Clone, Default)]
pub(super) struct Inputs {
    pub(super) qualifiers: FxHashMap<String, Layout>,
    pub(super) columns: FxHashSet<String>,
    pub(super) unknown_columns: bool,
    pub(super) catalog: Vec<CatalogInput>,
}

impl Inputs {
    fn extend(&mut self, other: Self) {
        self.qualifiers.extend(other.qualifiers);
        self.columns.extend(other.columns);
        self.unknown_columns |= other.unknown_columns;
        self.catalog.extend(other.catalog);
    }

    fn with(&self, other: &Self) -> Self {
        let mut combined = self.clone();
        combined.qualifiers.extend(
            other
                .qualifiers
                .iter()
                .map(|(qualifier, layout)| (qualifier.clone(), layout.clone())),
        );
        combined.columns.extend(other.columns.iter().cloned());
        combined.unknown_columns |= other.unknown_columns;
        combined.catalog.extend(other.catalog.iter().cloned());
        combined
    }
}

impl LocalScope {
    pub(super) fn register_chain(
        &mut self,
        chain: &TableWithJoins,
        is_cte: Option<&dyn Fn(&str) -> bool>,
    ) {
        let preceding = std::mem::take(&mut self.inputs);
        let current = self.join_inputs(chain, &preceding, is_cte);
        self.inputs = preceding;
        self.inputs.extend(current);
    }

    fn join_inputs(
        &mut self,
        chain: &TableWithJoins,
        preceding: &Inputs,
        is_cte: Option<&dyn Fn(&str) -> bool>,
    ) -> Inputs {
        let mut current = Inputs::default();
        self.register_factor(&chain.relation, preceding, &mut current, is_cte);
        for join in &chain.joins {
            self.register_factor(&join.relation, preceding, &mut current, is_cte);
            match crate::statements::keyed_lookups::join::join_constraint(&join.join_operator) {
                Some(JoinConstraint::UsingAlias(columns, alias)) => {
                    let qualifier = relation_part_key(&ident_key(alias));
                    let columns = columns
                        .iter()
                        .filter_map(|column| column.0.last()?.as_ident())
                        .map(ident_key)
                        .collect();
                    current.qualifiers.insert(
                        qualifier,
                        Layout {
                            columns,
                            complete: true,
                        },
                    );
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

    fn register_factor(
        &mut self,
        factor: &TableFactor,
        preceding: &Inputs,
        current: &mut Inputs,
        is_cte: Option<&dyn Fn(&str) -> bool>,
    ) {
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
            current.extend(self.join_inputs(table_with_joins, &preceding.with(current), is_cte));
            return;
        }
        current
            .catalog
            .extend(is_cte.and_then(|is_cte| CatalogInput::new(factor, is_cte)));
        let layout = factor_layout(factor);
        current.columns.extend(layout.columns.iter().cloned());
        current.unknown_columns |= !layout.complete;
        if let TableFactor::Table {
            name, alias: None, ..
        }
        | TableFactor::Function {
            name, alias: None, ..
        } = factor
        {
            current
                .qualifiers
                .insert(local_relation_key(name), layout.clone());
        }
        if let Some(qualifier) = factor_qualifier(factor) {
            let qualifier = relation_part_key(&qualifier);
            current.qualifiers.insert(qualifier, layout);
        }
    }
}
