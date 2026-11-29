use crate::idents::ident_key;
use crate::types::{SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event};
use sqlparser::ast::{
    ArgMode, ArrayElemTypeDef, DataType, ObjectName, ObjectType, OperateFunctionArg,
    ReferentialAction, Statement, TimezoneInfo,
};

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
            object_type: ObjectType::View,
            cascade: true,
            ..
        } => out.push(Event::Reset),
        Statement::DropExtension(drop)
            if drop.cascade_or_restrict == Some(ReferentialAction::Cascade) =>
        {
            out.push(Event::Reset);
        }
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
        Char(_) | Character(_) => "BPCHAR",
        Timestamp(_, TimezoneInfo::WithTimeZone | TimezoneInfo::Tz) => "TIMESTAMPTZ",
        Timestamp(_, _) => "TIMESTAMP",
        Time(_, TimezoneInfo::WithTimeZone | TimezoneInfo::Tz) => "TIMETZ",
        Time(_, _) => "TIME",
        Array(
            ArrayElemTypeDef::SquareBracket(inner, _) | ArrayElemTypeDef::Qualified(inner, _),
        ) => {
            let element = canonical_type(inner);
            return if element.ends_with("[]") {
                element
            } else {
                format!("{element}[]")
            };
        }
        Custom(name, _) => {
            return catalog_alias(name).map_or_else(|| data_type.to_string(), str::to_owned);
        }
        _ => return data_type.to_string(),
    }
    .into()
}

fn catalog_alias(name: &ObjectName) -> Option<&'static str> {
    let names = parts(name)?;
    let name = match names.as_slice() {
        [name] => name,
        [schema, name] if schema == "pg_catalog" => name,
        _ => return None,
    };
    Some(match name.as_str() {
        "_int2" => "SMALLINT[]",
        "_int4" => "INTEGER[]",
        "_int8" => "BIGINT[]",
        "_bool" => "BOOLEAN[]",
        "_float4" => "REAL[]",
        "_float8" => "DOUBLE PRECISION[]",
        "_numeric" => "NUMERIC[]",
        "_varchar" => "VARCHAR[]",
        "_bpchar" => "BPCHAR[]",
        "_timestamp" => "TIMESTAMP[]",
        "_timestamptz" => "TIMESTAMPTZ[]",
        "_time" => "TIME[]",
        "_timetz" => "TIMETZ[]",
        "bpchar" => "BPCHAR",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::Event;

    #[test]
    fn cascading_view_and_extension_drops_reset_definition_tracking() {
        let sql = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/repeated-definitions/migrations/0003.sql"
        ));
        let facts = crate::migration::extract_migration_facts(sql);
        assert_eq!(
            facts
                .definition_events
                .iter()
                .filter(|event| matches!(event, Event::Reset))
                .count(),
            2
        );
    }
}
