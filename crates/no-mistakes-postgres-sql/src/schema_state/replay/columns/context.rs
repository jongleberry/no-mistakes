use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::SchemaState;
use std::collections::BTreeSet;

#[derive(Default, Clone)]
pub(in crate::schema_state::replay) struct ReplayContext {
    pub(in crate::schema_state::replay) ambiguous_names: BTreeSet<String>,
    pub(in crate::schema_state::replay) views: BTreeSet<(String, String)>,
    pub(in crate::schema_state::replay) views_may_have_cascaded: bool,
}

impl ReplayContext {
    pub(in crate::schema_state::replay) fn record_ambiguous_create(
        &mut self,
        event: &crate::schema_state::SqlSchemaEventKind,
    ) {
        use crate::schema_state::SqlSchemaEventKind as Kind;
        match event {
            Kind::CreateTable(create) if create.table.schema.is_none() && !create.temporary => {
                self.ambiguous_names.insert(create.table.name.clone());
            }
            Kind::CreateView {
                name,
                temporary: false,
                ..
            } if name.schema.is_none() => {
                self.ambiguous_names.insert(name.name.clone());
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

    pub(in crate::schema_state::replay) fn create_view(
        &mut self,
        state: &SchemaState,
        name: &crate::schema_state::SqlQualifiedName,
        temporary: bool,
        if_not_exists: bool,
    ) {
        let schema = if temporary {
            "pg_temp".to_string()
        } else {
            super::super::resolve::creation_schema(state, name.schema.as_deref())
        };
        if if_not_exists
            && super::super::resolve::schema_name_taken(
                state,
                Some(&self.views),
                &schema,
                &name.name,
            )
        {
            return;
        }
        self.views.insert((schema, name.name.clone()));
    }

    pub(in crate::schema_state::replay) fn drop_view(
        &mut self,
        state: &SchemaState,
        name: &crate::schema_state::SqlQualifiedName,
    ) {
        if let Some(key) = self.resolve_view_key(state, name) {
            self.views.remove(&key);
        }
    }

    pub(in crate::schema_state::replay) fn alter_view(
        &mut self,
        state: &SchemaState,
        name: &crate::schema_state::SqlQualifiedName,
        new_name: &crate::schema_state::SqlQualifiedName,
        rename_only: bool,
    ) {
        if let Some(old_key) = self.resolve_view_key(state, name) {
            self.views.remove(&old_key);
            let target_schema = if rename_only {
                old_key.0
            } else {
                new_name.schema.clone().unwrap_or(old_key.0)
            };
            self.views.insert((target_schema, new_name.name.clone()));
        }
    }

    fn resolve_view_key(
        &self,
        state: &SchemaState,
        name: &crate::schema_state::SqlQualifiedName,
    ) -> Option<(String, String)> {
        if let Some(schema) = &name.schema {
            let key = (schema.clone(), name.name.clone());
            return self.views.contains(&key).then_some(key);
        }
        super::super::resolve::effective_search_path(state)
            .into_iter()
            .map(|schema| (schema, name.name.clone()))
            .find(|key| self.views.contains(key))
    }
}
