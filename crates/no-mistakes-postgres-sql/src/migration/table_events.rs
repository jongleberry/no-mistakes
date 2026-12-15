use crate::idents::{
    ident_key, object_name_identity, object_name_key, unwrap_expr, visit_function_args,
};
use crate::schema::{column_metadata, table_metadata};
use crate::types::SqlTableSchemaEvent;
use sqlparser::ast::{
    AlterTableOperation, ColumnDef, ColumnOption, DropBehavior, Expr, FunctionArguments,
    ObjectType, Statement,
};

mod creation_namespace;
mod positions;
mod transactions;
pub(super) use creation_namespace::{
    reapply as reapply_search_path, remap_ops as remap_search_path_ops, CreationNamespace,
};
pub(crate) use creation_namespace::{SearchPathOp, SearchPathOpKind};
pub(super) use positions::Positions;
pub(in crate::migration) use transactions::is_do_transaction_command;

pub(super) fn record(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    positions: &mut Positions,
    out: &mut Vec<SqlTableSchemaEvent>,
    namespace: &CreationNamespace,
) {
    match statement {
        Statement::CreateTable(table) => {
            let source_order =
                positions.take_statement("CREATE", tokens, &object_name_key(&table.name));
            if !positions.executed(&source_order) {
                return;
            }
            let relation_key = object_name_identity(&table.name);
            let creation_namespace = namespace.at_create();
            let uses_temp_namespace = crate::idents::relation_suffix_key(&relation_key)
                == relation_key
                && creation_namespace.schema(None) == Some("pg_temp");
            let explicit_temporary = table.temporary || relation_key.starts_with("pg_temp.");
            out.push(SqlTableSchemaEvent::Create {
                temporary: explicit_temporary || uses_temp_namespace,
                explicit_temporary,
                on_commit_drop: matches!(table.on_commit, Some(sqlparser::ast::OnCommit::Drop)),
                if_not_exists: table.if_not_exists,
                creation_namespace,
                columns_complete: table.query.is_none()
                    && table.like.is_none()
                    && table.clone.is_none()
                    && table.inherits.is_none()
                    && table.partition_of.is_none(),
                line: positions.line(&source_order),
                position_column: positions.column(&source_order),
                execution_position: None,
                source_order,
                table: object_name_key(&table.name),
                relation_key,
                unqualified_table: super::relation(&table.name),
                columns: table
                    .columns
                    .iter()
                    .zip(table_metadata(table).columns)
                    .map(|(definition, original)| {
                        let mut column = event_column(definition);
                        column.is_primary_key = original.is_primary_key;
                        column
                    })
                    .collect(),
            });
        }
        Statement::AlterTable(alter) => {
            let source_order =
                positions.take_statement("ALTER", tokens, &object_name_key(&alter.name));
            if !positions.executed(&source_order) {
                return;
            }
            // PostgreSQL executes AT_PASS_DROP before AT_PASS_ADD_COL within one ALTER TABLE.
            for operation in &alter.operations {
                if let AlterTableOperation::DropColumn {
                    if_exists,
                    column_names,
                    drop_behavior,
                    ..
                } = operation
                {
                    out.push(SqlTableSchemaEvent::DropColumn {
                        if_exists: alter.if_exists || *if_exists,
                        cascade: *drop_behavior == Some(DropBehavior::Cascade),
                        line: positions.line(&source_order),
                        position_column: positions.column(&source_order),
                        execution_position: None,
                        search_path: namespace.active_search_path(),
                        source_order: source_order.clone(),
                        table: object_name_key(&alter.name),
                        relation_key: object_name_identity(&alter.name),
                        unqualified_table: super::relation(&alter.name),
                        columns: column_names.iter().map(ident_key).collect(),
                    });
                }
            }
            for operation in &alter.operations {
                if let AlterTableOperation::AddColumn {
                    column_def,
                    if_not_exists,
                    ..
                } = operation
                {
                    out.push(SqlTableSchemaEvent::AddColumn {
                        table_if_exists: alter.if_exists,
                        if_not_exists: *if_not_exists,
                        line: positions.line(&source_order),
                        position_column: positions.column(&source_order),
                        execution_position: None,
                        search_path: namespace.active_search_path(),
                        source_order: source_order.clone(),
                        table: object_name_key(&alter.name),
                        relation_key: object_name_identity(&alter.name),
                        unqualified_table: super::relation(&alter.name),
                        column: event_column(column_def),
                    });
                }
            }
        }
        Statement::Drop {
            object_type: ObjectType::Table,
            if_exists,
            names,
            ..
        } => {
            for name in names {
                let source_order = positions.take_statement("DROP", tokens, &object_name_key(name));
                if !positions.executed(&source_order) {
                    continue;
                }
                out.push(SqlTableSchemaEvent::Drop {
                    if_exists: *if_exists,
                    on_commit_only: false,
                    line: positions.line(&source_order),
                    position_column: positions.column(&source_order),
                    execution_position: None,
                    search_path: namespace.active_search_path(),
                    source_order,
                    table: object_name_key(name),
                    relation_key: object_name_identity(name),
                    unqualified_table: super::relation(name),
                });
            }
        }
        _ => {}
    }
}

fn event_column(column: &ColumnDef) -> crate::SqlColumnMetadata {
    let mut metadata = column_metadata(column);
    metadata.name = ident_key(&column.name);
    for option in &column.options {
        if let ColumnOption::Generated {
            generation_expr: Some(expr),
            ..
        } = &option.option
        {
            metadata.generated_source_columns = crate::idents::collect_column_identities(expr);
            if let Expr::Function(function) = unwrap_expr(expr) {
                if let FunctionArguments::List(list) = &function.args {
                    metadata.generated_function_arg_columns.clear();
                    visit_function_args(&list.args, &mut |expr| {
                        let name = match unwrap_expr(expr) {
                            Expr::Identifier(name) => Some(ident_key(name)),
                            Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
                            _ => None,
                        };
                        metadata.generated_function_arg_columns.extend(name);
                    });
                }
            }
        }
    }
    metadata
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followups_on_commit_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followups_round9_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod followups_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
