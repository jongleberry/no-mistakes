use crate::schema_state::model::{OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::SchemaState;
use std::collections::BTreeSet;

#[derive(Default, Clone)]
pub(in crate::schema_state::replay) struct ReplayContext {
    pub(in crate::schema_state::replay) ambiguous_names: BTreeSet<String>,
    possible_relations: BTreeSet<(String, String)>,
    persistent_opaque_create: bool,
    temp_opaque_create: bool,
    proven_absent: BTreeSet<(String, String)>,
}

impl ReplayContext {
    pub(in crate::schema_state::replay) fn record_ambiguous_create(
        &mut self,
        event: &crate::schema_state::SqlSchemaEventKind,
    ) {
        use crate::schema_state::{
            SqlSchemaAuxiliaryEvent as Aux, SqlSchemaEventKind as Kind,
            SqlSchemaTableMutation as Mutation,
        };
        match event {
            Kind::CreateTable(create) if create.table.schema.is_none() && !create.temporary => {
                self.note_ambiguous_name(create.table.name.clone());
            }
            Kind::AlterTable {
                mutation: Mutation::RenameTable { new },
                ..
            }
            | Kind::OpaqueAlter {
                rename_target: Some(new),
                ..
            } => self.note_ambiguous_name(new.clone()),
            Kind::Auxiliary(aux) => match aux.as_ref() {
                Aux::CreateView(view) if !view.temporary && view.name.schema.is_none() => {
                    self.note_ambiguous_name(view.name.name.clone());
                }
                Aux::RenameView { new, .. } => self.note_ambiguous_name(new.clone()),
                Aux::SetViewSchema { name, schema, .. } => {
                    self.note_possible_relation_key((schema.clone(), name.name.clone()));
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub(in crate::schema_state::replay) fn note_ambiguous_name(&mut self, name: String) {
        self.proven_absent.retain(|(_, existing)| existing != &name);
        self.ambiguous_names.insert(name);
    }

    pub(in crate::schema_state::replay) fn note_possible_relation_key(
        &mut self,
        key: (String, String),
    ) {
        self.proven_absent.remove(&key);
        self.possible_relations.insert(key);
    }

    pub(in crate::schema_state::replay) fn note_opaque_create(&mut self) {
        self.persistent_opaque_create = true;
        self.temp_opaque_create = true;
        self.proven_absent.clear();
    }

    pub(in crate::schema_state::replay) fn note_opaque_temp_create(&mut self) {
        self.temp_opaque_create = true;
        self.proven_absent.retain(|(schema, _)| schema != "pg_temp");
    }

    pub(in crate::schema_state::replay) fn note_table_absent(&mut self, key: (String, String)) {
        self.possible_relations.remove(&key);
        self.proven_absent.insert(key);
    }

    pub(in crate::schema_state::replay) fn note_table_created(&mut self, key: &(String, String)) {
        self.proven_absent.remove(key);
    }

    pub(in crate::schema_state::replay) fn discard_temporary(&mut self) {
        self.temp_opaque_create = false;
        self.possible_relations
            .retain(|(schema, _)| schema != "pg_temp");
        self.proven_absent.retain(|(schema, _)| schema != "pg_temp");
    }

    pub(in crate::schema_state::replay) fn note_conditional_auxiliary(
        &mut self,
        state: &SchemaState,
        event: &crate::schema_state::SqlSchemaAuxiliaryEvent,
    ) {
        use crate::schema_state::SqlSchemaAuxiliaryEvent as Aux;
        match event {
            Aux::CreateView(view) if view.conditional => {
                let schema = if view.temporary {
                    "pg_temp".to_string()
                } else {
                    super::super::resolve::creation_schema(state, view.name.schema.as_deref())
                };
                self.note_possible_relation_key((schema, view.name.name.clone()));
            }
            Aux::RenameView {
                name,
                new,
                conditional: true,
                ..
            } => {
                if let Some((src_schema, _)) = super::super::resolve::relation_key(state, name) {
                    self.note_possible_relation_key((src_schema, new.clone()));
                } else if let Some(schema) = &name.schema {
                    self.note_possible_relation_key((schema.clone(), new.clone()));
                } else {
                    self.note_ambiguous_name(new.clone());
                }
            }
            Aux::SetViewSchema {
                name,
                schema,
                conditional: true,
                ..
            } => self.note_possible_relation_key((schema.clone(), name.name.clone())),
            _ => {}
        }
    }

    pub(in crate::schema_state::replay) fn may_exist(
        &self,
        table: &crate::schema_state::SqlQualifiedName,
    ) -> bool {
        let Some(schema) = &table.schema else {
            return self.ambiguous_names.contains(&table.name)
                || self
                    .possible_relations
                    .iter()
                    .any(|(_, name)| name == &table.name)
                || self.persistent_opaque_create
                || self.temp_opaque_create;
        };
        let key = (schema.clone(), table.name.clone());
        !self.proven_absent.contains(&key)
            && (self.ambiguous_names.contains(&table.name)
                || self.possible_relations.contains(&key)
                || if schema == "pg_temp" {
                    self.temp_opaque_create
                } else {
                    self.persistent_opaque_create
                })
    }

    pub(in crate::schema_state::replay) fn blocks_conditional_create(
        &self,
        state: &mut SchemaState,
        schema: &str,
        create: &crate::schema_state::SqlSchemaCreateTable,
        provenance: &SchemaProvenance,
    ) -> bool {
        let key = (schema.to_string(), create.table.name.clone());
        let reason = if !create.temporary
            && self.ambiguous_names.contains(&create.table.name)
            && !self.proven_absent.contains(&key)
        {
            "CREATE TABLE IF NOT EXISTS cannot prove name was not created under unknown search_path"
        } else if self.possible_relations.contains(&key) {
            "CREATE TABLE IF NOT EXISTS cannot prove name was not introduced by prior conditional DDL"
        } else {
            let opaque_possible = if create.temporary {
                self.temp_opaque_create
            } else {
                self.persistent_opaque_create
            };
            if opaque_possible && !self.proven_absent.contains(&key) {
                "CREATE TABLE IF NOT EXISTS cannot prove name was not created by prior opaque DDL"
            } else {
                return false;
            }
        };
        state.opaque_statements.push(OpaqueSchemaStatement {
            file: provenance.file.clone(),
            line: provenance.line,
            reason: reason.to_string(),
            target: Some(key),
            categories: SchemaCoverageCategory::ALL.to_vec(),
        });
        true
    }
}
