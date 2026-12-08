use crate::schema_state::{
    OpaqueTablePresence, SchemaCoverageCategory as Cat, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEventKind as Kind,
};

pub(super) fn make_named_mutation_conditional(event: &Auxiliary) -> Option<Auxiliary> {
    let conditional = match event {
        Auxiliary::ConditionalEnumMutation { .. }
        | Auxiliary::ConditionalRoutineMutation { .. } => event.clone(),
        Auxiliary::AddEnumValue { name, .. } | Auxiliary::RenameEnumValue { name, .. } => {
            Auxiliary::ConditionalEnumMutation {
                name: name.clone(),
                may_drop: false,
                cascade: false,
            }
        }
        Auxiliary::DropType { name, cascade, .. } => Auxiliary::ConditionalEnumMutation {
            name: name.clone(),
            may_drop: true,
            cascade: *cascade,
        },
        Auxiliary::DropFunction {
            target, cascade, ..
        } => Auxiliary::ConditionalRoutineMutation {
            target: target.clone(),
            replace: false,
            cascade: *cascade,
        },
        Auxiliary::CreateFunction(create) if create.replace => {
            Auxiliary::ConditionalRoutineMutation {
                target: create.target.clone(),
                replace: true,
                cascade: false,
            }
        }
        _ => return None,
    };
    Some(conditional)
}

pub(super) fn conditional_scope(
    kind: &Kind,
) -> (Option<&SqlQualifiedName>, Vec<Cat>, OpaqueTablePresence) {
    match kind {
        Kind::CreateTable(create) => {
            if create.temporary || create.table.schema.as_deref() == Some("pg_temp") {
                (
                    Some(&create.table),
                    Cat::ALL.to_vec(),
                    OpaqueTablePresence::TempTable(Some(create.table.name.clone())),
                )
            } else {
                (
                    Some(&create.table),
                    Cat::ALL.to_vec(),
                    OpaqueTablePresence::CreatedTable(create.table.clone()),
                )
            }
        }
        Kind::Auxiliary(event) => (
            event.relation(),
            event.affected_categories(),
            OpaqueTablePresence::None,
        ),
        Kind::AddColumnIdentity { table, .. } => (
            Some(table),
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            OpaqueTablePresence::None,
        ),
        Kind::CommentTable { table, .. } | Kind::CommentColumn { table, .. } => {
            (Some(table), vec![Cat::Columns], OpaqueTablePresence::None)
        }
        Kind::DropTable {
            table,
            cascade: false,
            ..
        } => (Some(table), Cat::ALL.to_vec(), OpaqueTablePresence::None),
        Kind::DropTable { cascade: true, .. }
        | Kind::DropIndex { .. }
        | Kind::DropSequence { .. }
        | Kind::AlterSequenceOwner { .. } => (None, Cat::ALL.to_vec(), OpaqueTablePresence::None),
        Kind::CreateSequence {
            name, temporary, ..
        } => {
            let presence = if *temporary || name.schema.as_deref() == Some("pg_temp") {
                OpaqueTablePresence::TempTable(Some(name.name.clone()))
            } else {
                OpaqueTablePresence::CreatedTable(name.clone())
            };
            (None, Cat::ALL.to_vec(), presence)
        }
        Kind::CreateIndex(index) => {
            let presence = index
                .name
                .as_ref()
                .map_or(OpaqueTablePresence::All, |name| {
                    OpaqueTablePresence::CreatedTable(SqlQualifiedName {
                        schema: index.table.schema.clone(),
                        name: name.name.clone(),
                    })
                });
            (Some(&index.table), vec![Cat::Indexes], presence)
        }
        _ => (None, Cat::ALL.to_vec(), OpaqueTablePresence::All),
    }
}

pub(super) fn conditional_table_change(
    table: &SqlQualifiedName,
    if_exists: bool,
    only: bool,
) -> Kind {
    Kind::OpaqueAlter {
        table: table.clone(),
        if_exists,
        only,
        categories: vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
        reason: "conditional schema statement may execute".to_string(),
        partition: None,
        invalidate_incoming_foreign_keys: false,
        rename_target: None,
    }
}
