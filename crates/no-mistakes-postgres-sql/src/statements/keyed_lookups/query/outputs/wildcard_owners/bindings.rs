use super::local_relation_key;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, relation_part_key};
use sqlparser::ast::{Expr, JoinConstraint, TableFactor, TableWithJoins};

pub(super) fn register_chain(
    chain: &TableWithJoins,
    local: &mut FxHashSet<String>,
    prefixes: &mut FxHashMap<*const TableFactor, FxHashSet<String>>,
    predicates: &mut FxHashMap<*const Expr, FxHashSet<String>>,
) {
    register_factor(&chain.relation, local, prefixes, predicates);
    for join in &chain.joins {
        register_factor(&join.relation, local, prefixes, predicates);
        match crate::statements::keyed_lookups::join::join_constraint(&join.join_operator) {
            Some(JoinConstraint::UsingAlias(_, alias)) => {
                local.insert(relation_part_key(&ident_key(alias)));
            }
            Some(JoinConstraint::On(predicate)) => {
                predicates.insert(std::ptr::from_ref(predicate), local.clone());
            }
            _ => {}
        }
    }
}

fn register_factor(
    factor: &TableFactor,
    local: &mut FxHashSet<String>,
    prefixes: &mut FxHashMap<*const TableFactor, FxHashSet<String>>,
    predicates: &mut FxHashMap<*const Expr, FxHashSet<String>>,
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
        prefixes.insert(std::ptr::from_ref(factor), local.clone());
    }
    match factor {
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
            ..
        } => {
            register_chain(table_with_joins, local, prefixes, predicates);
            return;
        }
        TableFactor::Table {
            name, alias: None, ..
        }
        | TableFactor::Function {
            name, alias: None, ..
        } => {
            local.insert(local_relation_key(name));
            if let Some(ident) = name.0.last().and_then(|part| part.as_ident()) {
                local.insert(relation_part_key(&ident_key(ident)));
            }
            return;
        }
        _ => {}
    }
    if let Some(qualifier) = crate::statements::keyed_lookups::table::factor_qualifier(factor) {
        local.insert(relation_part_key(&qualifier));
    }
}
