use crate::statements::value::is_placeholder_ident_at;
use sqlparser::ast::{ObjectName, ObjectNamePart, SetExpr, TableFactor, TableWithJoins};

/// Whether a table-factor identifier is exactly one of the generated interpolation
/// markers recovered by embedded-SQL extraction. The position check keeps user-authored
/// identifiers that happen to spell `sql_placeholder_N` ordinary relation names.
pub(super) fn recovered_relation_placeholder(body: &SetExpr, positions: &[(u32, u32)]) -> bool {
    if positions.is_empty() {
        return false;
    }
    let SetExpr::Select(select) = body else {
        return false;
    };
    select
        .from
        .iter()
        .any(|table| table_with_joins_has_placeholder(table, positions))
}

fn table_with_joins_has_placeholder(table: &TableWithJoins, positions: &[(u32, u32)]) -> bool {
    table_factor_has_placeholder(&table.relation, positions)
        || table
            .joins
            .iter()
            .any(|join| table_factor_has_placeholder(&join.relation, positions))
}

fn table_factor_has_placeholder(factor: &TableFactor, positions: &[(u32, u32)]) -> bool {
    match factor {
        TableFactor::Table { name, .. } => object_name_has_placeholder(name, positions),
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => table_with_joins_has_placeholder(table_with_joins, positions),
        _ => false,
    }
}

fn object_name_has_placeholder(name: &ObjectName, positions: &[(u32, u32)]) -> bool {
    name.0.iter().any(|part| {
        let ObjectNamePart::Identifier(identifier) = part else {
            return false;
        };
        is_placeholder_ident_at(identifier, Some(positions))
    })
}
