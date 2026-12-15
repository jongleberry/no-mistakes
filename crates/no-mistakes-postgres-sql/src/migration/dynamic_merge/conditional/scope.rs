use crate::schema_state::{
    OpaqueTablePresence, SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary,
    SqlSchemaEventKind as Kind,
};

pub(super) fn make_named_mutation_conditional(event: &Auxiliary) -> Option<Auxiliary> {
    let conditional = match event {
        Auxiliary::CreateEnum { name, .. } => {
            Auxiliary::ConditionalEnumCreation { name: name.clone() }
        }
        Auxiliary::ConditionalEnumCreation { .. }
        | Auxiliary::ConditionalEnumMutation { .. }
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
    OpaqueTablePresence,
) {
    match kind {
        Kind::CreateTable(create) => {
            if create.temporary || create.table.schema.as_deref() == Some("pg_temp") {
                (
                    Some(&create.table),
                    Cat::ALL.to_vec(),
                    OpaqueTablePresence::TempTable(
                        Some(create.table.name.clone()),
                        create.on_commit_drop,
                    ),
                )
            } else {
                (
                    Some(&create.table),
                    Cat::ALL.to_vec(),
                    OpaqueTablePresence::CreatedTable {
                        table: create.table.clone(),
                        if_not_exists: create.if_not_exists,
                        inherits: create.inherits.clone(),
                        partition_of: create.partition_of.clone(),
                    },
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
        Kind::CommentTable { table, .. } => (
            Some(table),
            vec![Cat::TableComments],
            OpaqueTablePresence::None,
        ),
        Kind::DropTable {
            table,
            cascade: false,
            ..
        } => (
            Some(table),
            Cat::ALL.to_vec(),
            OpaqueTablePresence::DroppedTable,
        ),
        Kind::CreateSequence {
            name,
            owned_by: None | Some(None),
            temporary: false,
            ..
        } => (Some(name), vec![], OpaqueTablePresence::CreatedSequence),
        Kind::DropTable { cascade: true, .. }
        | Kind::DropSequence { .. }
        | Kind::CreateSequence { .. }
        | Kind::AlterSequenceOwner { .. } => (None, Cat::ALL.to_vec(), OpaqueTablePresence::None),
        Kind::CreateIndex(index) => (
            Some(&index.table),
            vec![Cat::Indexes],
            OpaqueTablePresence::None,
        ),
        _ => (None, Cat::ALL.to_vec(), OpaqueTablePresence::All),
    }
}

pub(super) fn conditional_table_change(
    table: &crate::schema_state::SqlQualifiedName,
    if_exists: bool,
    only: bool,
    categories: Vec<Cat>,
    preserves_namespace: bool,
) -> Kind {
    Kind::OpaqueAlter {
        table: table.clone(),
        if_exists,
        only,
        categories,
        reason: "conditional ALTER TABLE statement may execute".to_string(),
        partition: None,
        attaches_partition: false,
        invalidate_incoming_foreign_keys: false,
        rename_target: None,
        displaced_columns: Vec::new(),
        introduced_column: None,
        preserves_namespace,
    }
}

pub(super) fn conditional_add_column(
    table: &crate::schema_state::SqlQualifiedName,
    if_exists: bool,
    only: bool,
    column: &crate::schema_state::SqlSchemaColumnDef,
    constraints: &[crate::schema_state::SqlSchemaConstraintDef],
) -> Kind {
    let preserves_namespace = constraints.is_empty()
        && !column.is_serial
        && column.identity.is_none()
        && column.default_expression.is_none()
        && column.generated_expression.is_none();
    // PostgreSQL records NOT NULL in pg_constraint without creating an index.
    let categories = match (preserves_namespace, column.nullable) {
        (true, true) => vec![Cat::Columns],
        (true, false) => vec![Cat::Columns, Cat::Constraints],
        (false, _) => vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
    };
    let mut event =
        conditional_table_change(table, if_exists, only, categories, preserves_namespace);
    if let Kind::OpaqueAlter {
        introduced_column, ..
    } = &mut event
    {
        *introduced_column = Some(column.name.clone());
    }
    event
}
