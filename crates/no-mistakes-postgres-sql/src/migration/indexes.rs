use super::qualified_relation;
use crate::schema::index_column_name;
use crate::types::{SqlCreateIndexMetadata, SqlDropIndexMetadata, SqlIndexParam};
use crate::{
    idents::{ident_key, object_name_identity},
    order_by_ascending,
};
use sqlparser::ast::{ColumnOption, IndexColumn, IndexType, ObjectName, TableConstraint};

pub(super) fn from_create_index(
    line: usize,
    source_order: usize,
    index: &sqlparser::ast::CreateIndex,
) -> SqlCreateIndexMetadata {
    let predicate = index.predicate.as_ref();
    let name = index.name.as_ref().map(object_name_identity);
    let columns = index_params(&index.columns);
    let leading_column = columns.first().and_then(|column| column.name.clone());
    SqlCreateIndexMetadata {
        table_name: qualified_relation(&index.table_name),
        table_identity: Some(object_name_identity(&index.table_name)),
        name,
        raw_name: index.name.as_ref().map(qualified_relation),
        leading_column,
        columns,
        include_columns: index.include.iter().map(ident_key).collect(),
        access_method: access_method(index.using.as_ref()),
        unique: index.unique,
        conditional_column: false,
        has_predicate: predicate.is_some(),
        unbound_predicate_call: predicate.is_some_and(super::predicate::unbound_call),
        not_null_predicate_column: predicate.and_then(super::predicate::not_null_predicate_column),
        predicate_key: predicate.map(super::predicate::predicate_key),
        line,
        source_order,
    }
}

/// The names of one `DROP INDEX` or `DROP TABLE`.
pub(super) fn from_drop(
    line: usize,
    source_order: usize,
    names: &[ObjectName],
) -> Vec<SqlDropIndexMetadata> {
    names
        .iter()
        .map(|name| SqlDropIndexMetadata {
            name: object_name_identity(name),
            line,
            source_order,
        })
        .collect()
}

pub(super) fn covering_from_table(
    table: &sqlparser::ast::CreateTable,
    line: usize,
    source_order: usize,
) -> Vec<SqlCreateIndexMetadata> {
    let mut indexes = Vec::new();
    indexes.extend(
        table
            .columns
            .iter()
            .filter_map(|column| covering_from_column(&table.name, column, line, source_order)),
    );
    indexes.extend(
        table.constraints.iter().filter_map(|constraint| {
            covering_constraint(&table.name, constraint, line, source_order)
        }),
    );
    indexes
}

pub(super) fn alter_columns(
    alter: &sqlparser::ast::AlterTable,
    line: usize,
    order: usize,
) -> impl Iterator<Item = SqlCreateIndexMetadata> + '_ {
    alter.operations.iter().filter_map(move |op| match op {
        sqlparser::ast::AlterTableOperation::AddColumn {
            column_def,
            if_not_exists,
            ..
        } => {
            let mut index = covering_from_column(&alter.name, column_def, line, order)?;
            index.conditional_column = *if_not_exists;
            Some(index)
        }
        _ => None,
    })
}

fn covering_from_column(
    table: &ObjectName,
    column: &sqlparser::ast::ColumnDef,
    line: usize,
    source_order: usize,
) -> Option<SqlCreateIndexMetadata> {
    let include = column
        .options
        .iter()
        .find_map(|option| match &option.option {
            ColumnOption::Unique(key) => Some(&key.include),
            ColumnOption::PrimaryKey(key) => Some(&key.include),
            _ => None,
        })?;
    Some(covering_unique(
        table,
        vec![named_param(&column.name)],
        include,
        line,
        source_order,
    ))
}

pub(super) fn covering_constraint(
    table: &ObjectName,
    constraint: &TableConstraint,
    line: usize,
    source_order: usize,
) -> Option<SqlCreateIndexMetadata> {
    let (columns, include) = match constraint {
        TableConstraint::Unique(key) => (&key.columns, &key.include),
        TableConstraint::PrimaryKey(key) => (&key.columns, &key.include),
        _ => return None,
    };
    Some(covering_unique(
        table,
        index_params(columns),
        include,
        line,
        source_order,
    ))
}

fn covering_unique(
    table: &ObjectName,
    columns: Vec<SqlIndexParam>,
    include: &[sqlparser::ast::Ident],
    line: usize,
    source_order: usize,
) -> SqlCreateIndexMetadata {
    SqlCreateIndexMetadata {
        table_name: qualified_relation(table),
        table_identity: Some(object_name_identity(table)),
        leading_column: columns.first().and_then(|column| column.name.clone()),
        columns,
        include_columns: include.iter().map(ident_key).collect(),
        unique: true,
        line,
        source_order,
        ..Default::default()
    }
}

fn named_param(name: &sqlparser::ast::Ident) -> SqlIndexParam {
    SqlIndexParam {
        name: Some(ident_key(name)),
        expression: name.value.clone(),
        ..Default::default()
    }
}

fn index_params(columns: &[IndexColumn]) -> Vec<SqlIndexParam> {
    columns.iter().map(index_param).collect()
}

fn index_param(column: &IndexColumn) -> SqlIndexParam {
    SqlIndexParam {
        name: index_column_name(column),
        expression: column.column.expr.to_string(),
        opclass: column.operator_class.as_ref().map(qualified_relation),
        ordering: match order_by_ascending(&column.column.options) {
            Some(true) => Some("asc".to_string()),
            Some(false) => Some("desc".to_string()),
            None => None,
        },
        nulls_ordering: match column.column.options.nulls_first {
            Some(true) => Some("first".to_string()),
            Some(false) => Some("last".to_string()),
            None => None,
        },
    }
}

fn access_method(using: Option<&IndexType>) -> String {
    match using {
        None | Some(IndexType::BTree) => "btree".to_string(),
        Some(IndexType::Hash) => "hash".to_string(),
        Some(other) => other.to_string().to_ascii_lowercase(),
    }
}
