use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_key};
use sqlparser::ast::{TableFactor, TableWithJoins};

pub(super) fn local_names(from: &[TableWithJoins]) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    for table in from {
        add_factor(&table.relation, &mut names);
        for join in &table.joins {
            add_factor(&join.relation, &mut names);
        }
    }
    names
}

fn add_factor(factor: &TableFactor, names: &mut FxHashSet<String>) {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } => names.extend(local_names(std::slice::from_ref(table_with_joins))),
        TableFactor::NestedJoin {
            alias: Some(alias), ..
        }
        | TableFactor::Derived {
            alias: Some(alias), ..
        }
        | TableFactor::TableFunction {
            alias: Some(alias), ..
        }
        | TableFactor::Function {
            alias: Some(alias), ..
        }
        | TableFactor::Table {
            alias: Some(alias), ..
        } => {
            names.insert(ident_key(&alias.name));
        }
        TableFactor::Table { name, .. } => {
            names.insert(object_name_key(name));
        }
        _ => {}
    }
}
