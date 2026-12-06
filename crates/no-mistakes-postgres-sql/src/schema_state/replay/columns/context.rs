use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::SchemaState;
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::schema_state::replay) struct ReplayContext {
    pub(in crate::schema_state::replay) ambiguous_names: BTreeSet<String>,
    pub(in crate::schema_state::replay) views: BTreeSet<(String, String)>,
}

impl ReplayContext {
    pub(in crate::schema_state::replay) fn record_ambiguous_create(
        &mut self,
        event: &crate::schema_state::SqlSchemaEventKind,
    ) {
        if let crate::schema_state::SqlSchemaEventKind::CreateTable(create) = event {
            if create.table.schema.is_none() && !create.temporary {
                self.ambiguous_names.insert(create.table.name.clone());
            }
        }
    }

    pub(in crate::schema_state::replay) fn blocks_conditional_create(
        &self,
        state: &mut SchemaState,
        schema: &str,
        create: &crate::schema_state::SqlSchemaCreateTable,
        provenance: &SchemaProvenance,
    ) -> bool {
        if create.temporary || !self.ambiguous_names.contains(&create.table.name) {
            return false;
        }
        state
            .opaque_statements
            .push(crate::schema_state::OpaqueSchemaStatement {
                file: provenance.file.clone(),
                line: provenance.line,
                reason: "CREATE TABLE IF NOT EXISTS cannot prove name was not created under unknown search_path"
                    .to_string(),
                target: Some((schema.to_string(), create.table.name.clone())),
                categories: crate::schema_state::SchemaCoverageCategory::ALL.to_vec(),
            });
        true
    }
}
