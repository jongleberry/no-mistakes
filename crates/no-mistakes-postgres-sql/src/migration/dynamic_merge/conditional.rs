use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaEvent, SqlSchemaEventKind as Kind,
};

pub(in crate::migration) fn record_uncertainty(events: &mut [SqlSchemaEvent]) {
    for event in events {
        let (target, categories) = match &event.kind {
            Kind::Opaque { .. }
            | Kind::OpaqueAlter { .. }
            | Kind::OpaqueIndex { .. }
            | Kind::UnknownSearchPath { .. } => continue,
            Kind::SearchPath { local, .. } => {
                event.kind = Kind::UnknownSearchPath {
                    local: Some(*local),
                };
                continue;
            }
            Kind::AddColumn { table, .. }
            | Kind::SetColumnNotNull { table, .. }
            | Kind::AddColumnIdentity { table, .. } => (
                Some(table),
                vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            ),
            Kind::AddConstraint { table, .. } | Kind::ValidateConstraint { table, .. } => (
                Some(table),
                vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            ),
            Kind::SetColumnDefault { table, .. } => (Some(table), vec![Cat::Columns]),
            Kind::DropTable {
                table,
                cascade: false,
                ..
            } => (Some(table), Cat::ALL.to_vec()),
            Kind::CreateIndex(index) => (Some(&index.table), vec![Cat::Indexes]),
            Kind::CommentTable { table, .. } | Kind::CommentColumn { table, .. } => {
                (Some(table), vec![Cat::Columns])
            }
            _ => (None, Cat::ALL.to_vec()),
        };
        event.kind = Kind::Opaque {
            target: target.cloned(),
            categories,
            reason: "conditional schema statement may execute".to_string(),
        };
    }
}
