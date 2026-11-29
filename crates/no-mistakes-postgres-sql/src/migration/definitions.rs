use crate::idents::ident_key;
use crate::types::{SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event};
use sqlparser::ast::{ArgMode, DataType, ObjectName, ObjectType, OperateFunctionArg, Statement};

pub(super) fn record(statement: &Statement, line: usize, out: &mut Vec<Event>) {
    match statement {
        Statement::CreateIndex(index) => {
            let Some((mut name, table)) = index
                .name
                .as_ref()
                .and_then(parts)
                .zip(parts(&index.table_name))
            else {
                return;
            };
            if name.len() == 1 && table.len() > 1 {
                name.splice(..0, table[..table.len() - 1].iter().cloned());
            }
            out.push(Event::Create {
                definition: SqlMigrationDefinition {
                    name,
                    argument_types: None,
                },
                index_table: Some(table),
                line,
            });
        }
        Statement::CreateFunction(function) if !function.temporary => {
            if let Some(name) = parts(&function.name) {
                out.push(Event::Create {
                    definition: function_identity(name, function.args.as_deref().unwrap_or(&[])),
                    index_table: None,
                    line,
                });
            }
        }
        Statement::DropFunction(drop) => {
            if drop.drop_behavior == Some(sqlparser::ast::DropBehavior::Cascade) {
                out.push(Event::Reset);
                return;
            }
            for function in &drop.func_desc {
                let Some(name) = parts(&function.name) else {
                    continue;
                };
                match &function.args {
                    Some(args) => out.push(Event::Drop(function_identity(name, args))),
                    None => out.push(Event::DropFunction(name)),
                }
            }
        }
        Statement::Drop {
            object_type: ObjectType::Index,
            names,
            ..
        } => out.extend(names.iter().filter_map(parts).map(Event::DropIndex)),
        Statement::Drop {
            object_type: ObjectType::Table | ObjectType::MaterializedView,
            names,
            cascade: false,
            ..
        } => out.extend(names.iter().filter_map(parts).map(Event::DropTable)),
        Statement::Drop {
            object_type:
                ObjectType::Schema | ObjectType::Table | ObjectType::MaterializedView | ObjectType::Type,
            ..
        }
        | Statement::AlterTable(_)
        | Statement::AlterSchema(_)
        | Statement::AlterFunction(_)
        | Statement::AlterIndex { .. }
        | Statement::Rollback { .. } => out.push(Event::Reset),
        _ => {}
    }
}

fn parts(name: &ObjectName) -> Option<Vec<String>> {
    name.0
        .iter()
        .map(|part| part.as_ident().map(ident_key))
        .collect()
}

fn function_identity(name: Vec<String>, args: &[OperateFunctionArg]) -> SqlMigrationDefinition {
    SqlMigrationDefinition {
        name,
        argument_types: Some(
            args.iter()
                .filter(|arg| arg.mode != Some(ArgMode::Out))
                .map(|arg| canonical_type(&arg.data_type))
                .collect(),
        ),
    }
}

fn canonical_type(data_type: &DataType) -> String {
    use DataType::*;
    match data_type {
        Int(_) | Int4(_) | Integer(_) => "INTEGER",
        Int2(_) | SmallInt(_) => "SMALLINT",
        Int8(_) | BigInt(_) => "BIGINT",
        Bool | Boolean => "BOOLEAN",
        Float4 | Real => "REAL",
        Float8 | DoublePrecision => "DOUBLE PRECISION",
        Dec(_) | Decimal(_) | Numeric(_) => "NUMERIC",
        CharVarying(_) | CharacterVarying(_) | Varchar(_) => "VARCHAR",
        _ => return data_type.to_string(),
    }
    .into()
}
