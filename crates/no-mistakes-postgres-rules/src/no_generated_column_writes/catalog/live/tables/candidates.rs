use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};
use no_mistakes_postgres_sql::{
    idents::relation_part_key,
    schema_state::{SqlSchemaEvent, SqlSchemaEventKind},
};

impl LiveTables<'_> {
    pub(in super::super) fn observe_schema(&mut self, event: &SqlSchemaEvent) {
        match &event.kind {
            SqlSchemaEventKind::CreateSchema {
                name,
                conditional: false,
            } => {
                self.fresh_schemas
                    .insert(relation_part_key(name), Default::default());
            }
            SqlSchemaEventKind::CreateSchema { name, .. } => {
                self.fresh_schemas.remove(&relation_part_key(name));
            }
            // Opaque execution and cascading drops can end an empty lifetime.
            SqlSchemaEventKind::Opaque { .. } => self.fresh_schemas.clear(),
            _ => {}
        }
    }
    // A known winner bounds the search but cannot disprove an excluded
    // earlier table. Preserve both outcomes when a different lookup may win.
    pub(in super::super) fn copy_earlier(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        name: &str,
        winner: &str,
        destination: Option<&str>,
        rename: Option<(&str, &str)>,
    ) {
        let Some(SqlCreationNamespace::Ordered(path)) = scope else {
            return;
        };
        if name != relation_suffix_key(name) || winner == name || winner.starts_with("pg_temp.") {
            return;
        }
        let mut copies = Vec::new();
        for schema in path {
            let key = format!("{schema}.{name}");
            if key == winner || self.occupied_views.contains(&key) {
                break;
            }
            copies.extend(
                self.copy_adds(name, destination.unwrap_or(&key), rename, |add| {
                    add.matches_schema(schema)
                }),
            );
        }
        self.unresolved_adds.extend(copies);
        self.unresolved_adds.sort_unstable();
        self.unresolved_adds.dedup();
    }
}
