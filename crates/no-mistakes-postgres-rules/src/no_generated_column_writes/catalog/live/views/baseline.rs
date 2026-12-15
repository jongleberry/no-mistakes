use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaAuxiliaryEvent, SqlSchemaEvent, SqlSchemaEventKind,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

mod annotate;
mod rewind;
mod tables;

pub(super) struct Annotated<'a> {
    pub(super) aux: &'a SqlSchemaAuxiliaryEvent,
    pub(super) scope: Option<&'a SqlCreationNamespace>,
    pub(super) targets_temp: bool,
    pub(super) possibly_temp: bool,
    pub(super) maybe_temp_schemas: Option<Vec<String>>,
    pub(super) source_proven: bool,
    pub(super) created_fresh: bool,
    pub(super) dest_fresh: bool,
    pub(super) fresh_dest_schemas: Vec<String>,
    pub(super) source_known_non_view: bool,
    pub(super) source_maybe_non_view: bool,
}

impl<'a> Annotated<'a> {
    pub(super) fn new(
        aux: &'a SqlSchemaAuxiliaryEvent,
        scope: Option<&'a SqlCreationNamespace>,
    ) -> Self {
        Self {
            aux,
            scope,
            targets_temp: false,
            possibly_temp: false,
            maybe_temp_schemas: None,
            source_proven: false,
            created_fresh: false,
            dest_fresh: false,
            fresh_dest_schemas: Vec::new(),
            source_known_non_view: false,
            source_maybe_non_view: false,
        }
    }
}

pub(in super::super::super) fn reconstruct_initial_views(
    mut views: BTreeSet<String>,
    baseline_tables: &BTreeSet<String>,
    schema: &[&SqlSchemaFileFacts],
    declared: Option<&str>,
) -> (BTreeSet<String>, BTreeMap<String, Vec<String>>) {
    let mut ordered_views = BTreeMap::new();
    let mut created_permanent = BTreeSet::new();
    let mut live_baseline = baseline_tables.clone();
    let mut table_state = tables::TableNonViewState::default();
    let mut annotated = Vec::new();
    for file in super::super::ordered_schema(schema) {
        let mut live_temp = BTreeSet::new();
        let mut live_temp_tables = BTreeMap::new();
        let mut temp_active = false;
        let table_events = collect_table_events(file);
        let view_events = collect_view_events(file);
        let (mut ti, mut vi) = (0, 0);
        while ti < table_events.len() || vi < view_events.len() {
            let take_table = match (table_events.get(ti), view_events.get(vi)) {
                (Some(t), Some(v)) => {
                    (t.source_order(), t.position())
                        <= (v.source_order.as_slice(), v.execution_position())
                }
                (Some(_), None) => true,
                (None, _) => false,
            };
            if take_table {
                if matches!(
                    table_events[ti],
                    SqlTableSchemaEvent::Create { temporary, relation_key, .. }
                        if *temporary || relation_key.starts_with("pg_temp.")
                ) {
                    temp_active = true;
                }
                tables::record_table_event(
                    table_events[ti],
                    file,
                    declared,
                    &mut live_temp_tables,
                    (&mut created_permanent, &mut live_baseline),
                    &mut table_state,
                );
                ti += 1;
            } else {
                let event = view_events[vi];
                vi += 1;
                if matches!(
                    event.kind,
                    SqlSchemaEventKind::DiscardSession
                        | SqlSchemaEventKind::DiscardTemp { conditional: false }
                ) {
                    live_temp.clear();
                    live_temp_tables.clear();
                } else if let SqlSchemaEventKind::Auxiliary(aux) = &event.kind {
                    let scope = event
                        .search_path
                        .as_ref()
                        .or_else(|| file.search_path_before(event.execution_position()));
                    annotated.push(annotate::annotate_event(
                        aux,
                        scope,
                        declared,
                        (&mut live_temp, &live_temp_tables, &mut temp_active),
                        (&mut created_permanent, &live_baseline),
                        &mut table_state,
                    ));
                }
            }
        }
    }
    for item in annotated.into_iter().rev() {
        if !item.targets_temp {
            rewind::rewind_event(&mut views, &mut ordered_views, item, declared);
        }
    }
    (views, ordered_views)
}

fn collect_table_events(file: &SqlSchemaFileFacts) -> Vec<&SqlTableSchemaEvent> {
    let mut events: Vec<_> = file
        .table_events
        .iter()
        .filter(|event| {
            matches!(
                event,
                SqlTableSchemaEvent::Create { .. } | SqlTableSchemaEvent::Drop { .. }
            )
        })
        .collect();
    events.sort_by(|l, r| {
        l.source_order()
            .cmp(r.source_order())
            .then(l.position().cmp(&r.position()))
    });
    events
}

fn collect_view_events(file: &SqlSchemaFileFacts) -> Vec<&SqlSchemaEvent> {
    let mut events: Vec<_> = file
        .schema_events
        .iter()
        .filter(|e| super::is_view_event(e))
        .collect();
    events.sort_by(|l, r| {
        l.source_order
            .cmp(&r.source_order)
            .then(l.execution_position().cmp(&r.execution_position()))
    });
    events
}

pub(super) fn permanent_table_key(
    relation_key: &str,
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
) -> String {
    if relation_suffix_key(relation_key) == relation_key {
        if let Some(schema) = scope.and_then(|sp| sp.schema(declared)) {
            return format!("{schema}.{relation_key}");
        }
    }
    relation_key.to_owned()
}

pub(super) fn rename_dest(source: &str, new_bare: &str) -> String {
    let bare = relation_suffix_key(source);
    format!("{}{new_bare}", &source[..source.len() - bare.len()])
}

pub(super) fn is_pg_temp(schema: Option<&str>) -> bool {
    schema.is_some_and(|name| relation_part_key(name) == "pg_temp")
}
