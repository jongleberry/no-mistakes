//! Which names of a statement it writes.
use super::Collect;
use crate::access::SqlAccess;
use sqlparser::ast::{
    CopySource, Expr, FromTable, Ident, ObjectName, SelectInto, SetExpr, Statement, Table,
    TableFactor, TableObject,
};

fn table_name(factor: &TableFactor) -> Option<&ObjectName> {
    match factor {
        TableFactor::Table {
            name, args: None, ..
        } => Some(name),
        _ => None,
    }
}

/// Relation names the statement changes.
pub(super) fn written(statement: &Statement) -> Vec<&ObjectName> {
    match statement {
        Statement::Insert(insert) => match &insert.table {
            TableObject::TableName(name) => vec![name],
            _ => Vec::new(),
        },
        Statement::Update(update) => table_name(&update.table.relation).into_iter().collect(),
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            from.iter()
                .filter_map(|table| table_name(&table.relation))
                .collect()
        }
        Statement::Merge(merge) => table_name(&merge.table).into_iter().collect(),
        Statement::Truncate(truncate) => truncate.table_names.iter().map(|t| &t.name).collect(),
        Statement::AlterTable(alter) => vec![&alter.name],
        Statement::CreateTable(table) => vec![&table.name],
        Statement::CreateIndex(index) => vec![&index.table_name],
        Statement::CreateView(view) => vec![&view.name],
        Statement::AlterView(view) => vec![&view.name],
        Statement::CreatePolicy(policy) => vec![&policy.table_name],
        Statement::AlterPolicy(policy) => vec![&policy.table_name],
        Statement::Copy {
            source: CopySource::Table { table_name, .. },
            to: false,
            ..
        } => vec![table_name],
        _ => Vec::new(),
    }
}

/// What a statement does to the names it does not write.
pub(super) fn other_relations(
    statement: &Statement,
    classify: impl Fn(&Statement) -> SqlAccess,
) -> SqlAccess {
    if matches!(statement, Statement::Query(_)) || !written(statement).is_empty() {
        SqlAccess::Read
    } else {
        classify(statement)
    }
}

/// The tables `SELECT ... INTO` creates.
pub(super) fn into_names(into: &SelectInto) -> impl Iterator<Item = ObjectName> + '_ {
    into.targets.iter().filter_map(|target| match target {
        Expr::Identifier(name) => Some(ObjectName::from(vec![name.clone()])),
        Expr::CompoundIdentifier(names) => Some(ObjectName::from(names.clone())),
        _ => None,
    })
}

/// `INSERT INTO items AS i` binds `i`.
pub(super) fn insert_alias(statement: &Statement) -> Option<&Ident> {
    match statement {
        Statement::Insert(insert) => insert.table_alias.as_ref().map(|alias| &alias.alias),
        _ => None,
    }
}

/// `EXPLAIN` reads and writes what the statement it explains does.
pub(super) fn explained(statement: &Statement) -> &Statement {
    match statement {
        Statement::Explain { statement, .. } => statement,
        _ => statement,
    }
}

/// `TABLE name` bodies, alone or as operands of a set operation. A nested query
/// is visited on its own.
pub(super) fn table_bodies(collect: &mut Collect, body: &SetExpr) {
    match body {
        SetExpr::Table(table) => table_body(collect, table),
        SetExpr::SetOperation { left, right, .. } => {
            table_bodies(collect, left);
            table_bodies(collect, right);
        }
        _ => {}
    }
}

fn table_body(collect: &mut Collect, table: &Table) {
    let Some(name) = &table.table_name else {
        return;
    };
    let parts = table.schema_name.iter().chain([name]);
    let name = ObjectName::from(parts.cloned().collect::<Vec<_>>());
    if !collect.scope.is_cte(&name) {
        collect.relation(&name, SqlAccess::Read);
    }
}

pub(super) fn alias(factor: &TableFactor) -> Option<&Ident> {
    let alias = match factor {
        TableFactor::Table { alias, .. }
        | TableFactor::Derived { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::NestedJoin { alias, .. }
        | TableFactor::UNNEST { alias, .. } => alias,
        _ => return None,
    };
    alias.as_ref().map(|alias| &alias.name)
}
