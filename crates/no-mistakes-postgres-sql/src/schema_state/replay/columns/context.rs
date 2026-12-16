use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::SchemaState;
use std::collections::BTreeSet;

#[derive(Default, Clone)]
pub(in crate::schema_state::replay) struct ReplayContext {
    pub(in crate::schema_state::replay) operators: super::super::operators::History,
    pub(in crate::schema_state::replay) ambiguous_names: BTreeSet<String>,
    pub(in crate::schema_state::replay) uncertain_temp_names: BTreeSet<String>,
}

impl ReplayContext {
    pub(in crate::schema_state::replay) fn record_ambiguous_create(
        &mut self,
        event: &crate::schema_state::SqlSchemaEventKind,
    ) {
        use crate::schema_state::{SqlSchemaAuxiliaryEvent as Aux, SqlSchemaEventKind as Kind};
        match event {
            Kind::CreateTable(create) if create.table.schema.is_none() && !create.temporary => {
                self.ambiguous_names.insert(create.table.name.clone());
            }
            Kind::Auxiliary(aux) => {
                if let Aux::CreateView(view) = aux.as_ref() {
                    if !view.temporary && view.name.schema.is_none() {
                        self.ambiguous_names.insert(view.name.name.clone());
                    }
                }
            }
            _ => {}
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
            .record_opaque_statement(crate::schema_state::OpaqueSchemaStatement {
                file: provenance.file.clone(),
                line: provenance.line,
                replay_step: provenance.replay_step,
                query_catalog_only: false,
                preserves_namespace: provenance.preserves_namespace,
                reason: "CREATE TABLE IF NOT EXISTS cannot prove name was not created under unknown search_path"
                    .to_string(),
                target: Some((schema.to_string(), create.table.name.clone())),
                categories: crate::schema_state::SchemaCoverageCategory::ALL.to_vec(),
                view_kind: None,
            });
        true
    }
}
