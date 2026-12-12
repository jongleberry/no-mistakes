use super::CatalogConflict;
use crate::catalog::snapshot::{
    Snapshot, SnapshotEnum, SnapshotFunction, SnapshotTable, SnapshotView,
};
use no_mistakes_postgres_sql::{SchemaCoverageCategory, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

mod enums;
mod function_definition;
mod functions;

pub(in crate::catalog) use functions::{canonical_identity_index, migration_identity_key};
mod view_definition;
mod views;

pub(super) struct ReconciledView {
    pub(super) available: BTreeSet<SchemaCoverageCategory>,
    pub(super) observed: bool,
}

#[derive(Default)]
pub(super) struct ReconciledObjects {
    pub(super) overlay: ObjectOverlay,
    pub(super) views: BTreeMap<(String, String), ReconciledView>,
}

#[derive(Default)]
pub(super) struct ObjectOverlay {
    pub(super) tables: BTreeMap<String, Option<SnapshotTable>>,
    pub(super) views: BTreeMap<String, Option<SnapshotView>>,
    pub(super) functions: BTreeMap<String, Option<SnapshotFunction>>,
    pub(super) enums: BTreeMap<String, Option<SnapshotEnum>>,
}

impl ObjectOverlay {
    pub(super) fn apply(self, snapshot: &mut Snapshot) {
        apply_map(&mut snapshot.tables, self.tables);
        apply_map(&mut snapshot.views, self.views);
        apply_map(&mut snapshot.functions, self.functions);
        apply_map(&mut snapshot.enums, self.enums);
    }
}

fn apply_map<T>(map: &mut BTreeMap<String, T>, overlay: BTreeMap<String, Option<T>>) {
    for (key, value) in overlay {
        if let Some(value) = value {
            map.insert(key, value);
        } else {
            map.remove(&key);
        }
    }
}

pub(super) fn extend_catalog_only(
    sql: &mut Snapshot,
    functions: BTreeMap<String, SnapshotFunction>,
    enums: BTreeMap<String, SnapshotEnum>,
    views: BTreeMap<String, SnapshotView>,
    observed_schema: Option<&str>,
    replay_schema: Option<&str>,
) {
    sql.functions.extend(
        functions
            .into_iter()
            .map(|(key, value)| (output_key(&key, observed_schema, replay_schema), value)),
    );
    sql.enums.extend(
        enums
            .into_iter()
            .map(|(key, value)| (output_key(&key, observed_schema, replay_schema), value)),
    );
    sql.views.extend(
        views
            .into_iter()
            .map(|(key, value)| (output_key(&key, observed_schema, replay_schema), value)),
    );
}

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::skip::SkippedObjects,
    pg_catalog_relations: Option<&BTreeSet<String>>,
) -> ReconciledObjects {
    let mut reconciled = views::reconcile(
        state,
        scope,
        sql,
        source,
        conflicts,
        skipped_objects,
        pg_catalog_relations,
    );
    functions::reconcile(
        state,
        scope,
        sql,
        source,
        conflicts,
        skipped_objects,
        &mut reconciled.overlay,
    );
    enums::reconcile(
        state,
        scope,
        sql,
        source,
        conflicts,
        skipped_objects,
        &mut reconciled.overlay,
    );
    reconciled
}

pub(super) fn output_key(
    key: &str,
    observed_schema: Option<&str>,
    replay_schema: Option<&str>,
) -> String {
    if let Some(open) = signature_open(key) {
        let (name, arguments) = key.split_at(open);
        let name = super::coverage::output_key(name, observed_schema, replay_schema);
        return format!("{name}{arguments}");
    }
    super::coverage::output_key(key, observed_schema, replay_schema)
}

pub(super) fn apply_table_overlay(
    snapshot: &mut Snapshot,
    overlay: BTreeMap<String, Option<SnapshotTable>>,
) {
    for (key, candidate) in overlay {
        if let Some(candidate) = candidate {
            snapshot.tables.insert(key, candidate);
        } else {
            snapshot.tables.remove(&key);
        }
    }
}

fn signature_open(key: &str) -> Option<usize> {
    let mut quoted = false;
    for (index, byte) in key.bytes().enumerate() {
        match byte {
            b'"' => quoted = !quoted,
            b'(' if !quoted => return Some(index),
            _ => {}
        }
    }
    None
}
