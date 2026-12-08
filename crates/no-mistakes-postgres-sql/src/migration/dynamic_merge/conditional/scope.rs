use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEventKind as Kind,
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
) -> (
    Option<&crate::schema_state::SqlQualifiedName>,
    Vec<Cat>,
    bool,
) {
    match kind {
        Kind::CreateTable(create) => {
            let target = (!create.temporary).then_some(&create.table);
            (target, Cat::ALL.to_vec(), !create.temporary)
        }
        Kind::Auxiliary(event) => (event.relation(), event.affected_categories(), false),
        Kind::AddColumnIdentity { table, .. } => (
            Some(table),
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            false,
        ),
        Kind::CommentTable { table, .. } | Kind::CommentColumn { table, .. } => {
            (Some(table), vec![Cat::Columns], false)
        }
        Kind::DropTable {
            table,
            cascade: false,
            ..
        } => (Some(table), Cat::ALL.to_vec(), false),
        Kind::CreateIndex(index) => (Some(&index.table), vec![Cat::Indexes], false),
        _ => (None, Cat::ALL.to_vec(), true),
    }
}

pub(super) fn conditional_table_change(
    table: &crate::schema_state::SqlQualifiedName,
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
