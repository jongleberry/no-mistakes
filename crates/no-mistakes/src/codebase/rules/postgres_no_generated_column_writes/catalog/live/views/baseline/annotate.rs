use super::super::temp_deps::{classify_view_temp_deps, TempDepClass};
use super::super::view_identity;
use super::tables::{temp_resolution, TableNonViewState, TempResolution};
use super::{is_pg_temp, rename_dest, Annotated};
use crate::codebase::postgres::idents::relation_part_key;
use no_mistakes_postgres_sql::schema_state::{SqlQualifiedName, SqlSchemaAuxiliaryEvent};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

fn annotate_create(
    view: &no_mistakes_postgres_sql::schema_state::SqlSchemaCreateView,
    (scope, declared, created, baseline_tables, non_view): (
        Option<&SqlCreationNamespace>,
        Option<&str>,
        &mut BTreeSet<String>,
        &BTreeSet<String>,
        &mut TableNonViewState,
    ),
    (live_temp, live_temp_tables, temp_active): (
        &mut BTreeSet<String>,
        &BTreeMap<String, bool>,
        &mut bool,
    ),
    out: &mut Annotated<'_>,
) {
    let bare = relation_part_key(&view.name.name);
    let active = *temp_active || !live_temp.is_empty() || !live_temp_tables.is_empty();
    let dep = if view.temporary {
        TempDepClass::DefiniteTemp
    } else {
        classify_view_temp_deps(
            view,
            scope,
            active,
            |b| live_temp.contains(b) || live_temp_tables.contains_key(b),
            |k| created.contains(k) || non_view.known.contains(k) || baseline_tables.contains(k),
        )
    };
    let ord_temp = view.name.schema.is_none()
        && *temp_active
        && matches!(scope, Some(SqlCreationNamespace::Ordered(r)) if r.first().map(String::as_str) == Some("pg_temp"));
    let ns_temp = view.name.schema.is_none() && scope.and_then(|s| s.schema(declared)) == Some("pg_temp");
    if dep == TempDepClass::PossiblyTemp && !ord_temp && !ns_temp {
        out.possibly_temp = true;
        return;
    }
    out.targets_temp = dep == TempDepClass::DefiniteTemp
        || is_pg_temp(view.name.schema.as_deref())
        || ord_temp
        || ns_temp;
    if out.targets_temp {
        *temp_active = true;
        live_temp.insert(bare);
    } else {
        let key = view_identity(&view.name, scope, declared);
        out.created_fresh = non_view.clear_key(&key);
        created.insert(key);
    }
}

pub(super) fn annotate_event<'a>(
    aux: &'a SqlSchemaAuxiliaryEvent,
    scope: Option<&'a SqlCreationNamespace>,
    declared: Option<&str>,
    temp: (&mut BTreeSet<String>, &BTreeMap<String, bool>, &mut bool),
    created_and_base: (&mut BTreeSet<String>, &BTreeSet<String>),
    non_view: &mut TableNonViewState,
) -> Annotated<'a> {
    let (live_temp, live_temp_tables, temp_active) = temp;
    let (created, baseline_tables) = created_and_base;
    let mut out = Annotated::new(aux, scope);
    match aux {
        SqlSchemaAuxiliaryEvent::CreateView(view) => annotate_create(
            view,
            (scope, declared, created, baseline_tables, non_view),
            (live_temp, live_temp_tables, temp_active),
            &mut out,
        ),
        SqlSchemaAuxiliaryEvent::DropView { name, .. } => {
            let bare = relation_part_key(&name.name);
            match temp_resolution(name, scope, live_temp, created) {
                TempResolution::DefiniteTemp => {
                    out.targets_temp = true;
                    live_temp.remove(&bare);
                }
                TempResolution::AmbiguousEarlier(earlier) => out.maybe_temp_schemas = Some(earlier),
                TempResolution::Permanent => {
                    let key = view_identity(name, scope, declared);
                    created.remove(&key);
                    non_view.forget_seen(&key);
                }
            }
        }
        SqlSchemaAuxiliaryEvent::RenameView {
            name,
            new,
            if_exists,
            ..
        } => {
            let mut state = MoveState { scope, declared, live_temp, created, non_view };
            annotate_move_event(name, &relation_part_key(new), false, *if_exists, &mut state, &mut out);
        }
        SqlSchemaAuxiliaryEvent::SetViewSchema {
            name,
            schema,
            if_exists,
            ..
        } => {
            let bare = relation_part_key(&name.name);
            let dest_schema = relation_part_key(schema);
            if dest_schema == "pg_temp" {
                out.targets_temp = true;
                live_temp.remove(&bare);
            } else {
                let mut state = MoveState { scope, declared, live_temp, created, non_view };
                annotate_move_event(name, &dest_schema, true, *if_exists, &mut state, &mut out);
            }
        }
        _ => {}
    }
    out
}

struct MoveState<'a> {
    scope: Option<&'a SqlCreationNamespace>,
    declared: Option<&'a str>,
    live_temp: &'a mut BTreeSet<String>,
    created: &'a mut BTreeSet<String>,
    non_view: &'a mut TableNonViewState,
}

fn annotate_move_event(
    name: &SqlQualifiedName,
    target_part: &str,
    is_schema_move: bool,
    if_exists: bool,
    state: &mut MoveState<'_>,
    out: &mut Annotated<'_>,
) {
    let bare = relation_part_key(&name.name);
    match temp_resolution(name, state.scope, state.live_temp, state.created) {
        TempResolution::DefiniteTemp => {
            out.targets_temp = true;
            state.live_temp.remove(&bare);
            if !is_schema_move {
                state.live_temp.insert(target_part.to_owned());
            }
        }
        TempResolution::AmbiguousEarlier(earlier) => {
            out.source_known_non_view = earlier
                .iter()
                .all(|s| state.non_view.known.contains(&format!("{s}.{bare}")));
            if is_schema_move {
                state.non_view.clear_key(&format!("{target_part}.{bare}"));
            } else {
                for s in &earlier {
                    state.non_view.clear_key(&format!("{s}.{target_part}"));
                }
            }
            out.maybe_temp_schemas = Some(earlier);
        }
        TempResolution::Permanent => {
            let source = view_identity(name, state.scope, state.declared);
            let dest = if is_schema_move { format!("{target_part}.{bare}") } else { rename_dest(&source, target_part) };
            out.source_known_non_view = state.non_view.known.contains(&source);
            out.source_maybe_non_view = state.non_view.source_maybe_non_view(&source, &bare);
            out.dest_fresh = state.non_view.clear_key(&dest);
            if !is_schema_move && name.schema.is_none() {
                out.fresh_dest_schemas = super::tables::take_ordered_fresh_dests(state.scope, target_part, state.non_view);
                out.dest_fresh |= !out.fresh_dest_schemas.is_empty();
            }
            out.source_proven = !if_exists || state.created.contains(&source);
            if out.source_proven {
                state.created.remove(&source);
                state.created.insert(dest);
            }
        }
    }
}
