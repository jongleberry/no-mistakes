use crate::idents::ident_key;
use crate::types::{SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event};
use sqlparser::ast::{
    ArgMode, DropBehavior, ObjectName, ObjectType, OperateFunctionArg, ReferentialAction, Statement,
};

mod barriers;
mod signature;
pub(super) use barriers::Barriers;
use signature::canonical_type;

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
            if drop.drop_behavior == Some(DropBehavior::Cascade) {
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
        Statement::DropDomain(drop) if drop.drop_behavior == Some(DropBehavior::Cascade) => {
            out.push(Event::Reset);
        }
        Statement::DropOperatorClass(drop) if drop.drop_behavior == Some(DropBehavior::Cascade) => {
            out.push(Event::Reset);
        }
        Statement::DropOperatorFamily(drop)
            if drop.drop_behavior == Some(DropBehavior::Cascade) =>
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
        | Statement::Rollback { .. }
        | Statement::Execute { .. } => out.push(Event::Reset),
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

#[cfg(test)]
mod tests {
    use super::Event;

    #[test]
    fn only_cascading_domain_operator_class_and_operator_family_drops_reset_tracking() {
        let sql = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-redundant-index/fixture/cascading-definition-drops.sql"
        ));
        let facts = crate::migration::extract_migration_facts(sql);
        assert_eq!(
            facts
                .definition_events
                .iter()
                .filter(|event| matches!(event, Event::Reset))
                .count(),
            3
        );
    }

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
