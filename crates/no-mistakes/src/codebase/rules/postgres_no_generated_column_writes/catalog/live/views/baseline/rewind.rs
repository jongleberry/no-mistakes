use super::super::view_identity;
use super::super::lookup::rewind_bare_rename;
use super::{rename_dest, Annotated};
use crate::codebase::postgres::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::schema_state::SqlSchemaAuxiliaryEvent;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn rewind_event(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    item: Annotated<'_>,
    declared: Option<&str>,
) {
    match item.aux {
        SqlSchemaAuxiliaryEvent::CreateView(view)
            if !view.temporary && (!view.replace || item.created_fresh || item.possibly_temp) =>
        {
            let key = view_identity(&view.name, item.scope, declared);
            if item.possibly_temp {
                downgrade_snapshot_view(views, ordered_views, view, &key);
            } else if !views.remove(&key) && relation_suffix_key(&key) == key {
                if let Some(found) = unique_suffix_match(views, &key) {
                    views.remove(&found);
                }
            }
        }
        SqlSchemaAuxiliaryEvent::DropView {
            name,
            if_exists: false,
            ..
        } => {
            let key = view_identity(name, item.scope, declared);
            if item.maybe_temp_schemas.is_none() && !key.starts_with("pg_temp.") {
                views.insert(key);
                if name.schema.is_none() {
                    let schemas = super::super::lookup::ordered_schemas(item.scope);
                    if !schemas.is_empty() {
                        ordered_views.insert(relation_part_key(&name.name), schemas);
                    }
                }
            }
        }
        SqlSchemaAuxiliaryEvent::RenameView {
            name,
            new,
            if_exists,
            ..
        } => rewind_rename(views, ordered_views, &item, name, new, *if_exists, declared),
        SqlSchemaAuxiliaryEvent::SetViewSchema {
            name,
            schema,
            if_exists,
            ..
        } => rewind_set_schema(views, ordered_views, &item, name, schema, *if_exists, declared),
        _ => {}
    }
}

fn rewind_rename(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    item: &Annotated<'_>,
    name: &no_mistakes_postgres_sql::schema_state::SqlQualifiedName,
    new: &str,
    if_exists: bool,
    declared: Option<&str>,
) {
    let new_bare = relation_part_key(new);
    let bare = relation_part_key(&name.name);
    if let Some(earlier) = &item.maybe_temp_schemas {
        for s in earlier {
            let dest = format!("{s}.{new_bare}");
            if views.contains(&dest) && !item.source_known_non_view {
                if !if_exists {
                    views.remove(&dest);
                }
                views.insert(format!("{s}.{bare}"));
            }
        }
        return;
    }
    let source = view_identity(name, item.scope, declared);
    if source == relation_suffix_key(&source) {
        if let Some(()) = rewind_bare_rename(views, item, &source, &bare, &new_bare, if_exists) {
            return;
        }
    }
    if item.source_proven || item.dest_fresh {
        if source != relation_suffix_key(&source) {
            if views.remove(&rename_dest(&source, &new_bare)) || !if_exists {
                views.insert(source);
            }
        } else if views.remove(&new_bare) {
            views.insert(source);
        } else if let Some(found) = unique_suffix_match(views, &new_bare) {
            views.remove(&found);
            let prefix = &found[..found.len() - relation_suffix_key(&found).len()];
            views.insert(format!("{prefix}{source}"));
        } else if !if_exists {
            views.insert(source);
        }
    } else if !item.source_known_non_view {
        let has_dest = if source != relation_suffix_key(&source) {
            views.contains(&rename_dest(&source, &new_bare))
        } else {
            views.contains(&new_bare) || unique_suffix_match(views, &new_bare).is_some()
        };
        if has_dest {
            insert_guarded_source(views, ordered_views, &source, &bare, item.source_maybe_non_view);
        }
    }
}

fn rewind_set_schema(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    item: &Annotated<'_>,
    name: &no_mistakes_postgres_sql::schema_state::SqlQualifiedName,
    schema: &str,
    if_exists: bool,
    declared: Option<&str>,
) {
    let bare = relation_part_key(&name.name);
    let dest = format!("{}.{bare}", relation_part_key(schema));
    if let Some(earlier) = &item.maybe_temp_schemas {
        if views.contains(&dest) && earlier.len() == 1 && !item.source_known_non_view {
            if !if_exists {
                views.remove(&dest);
            }
            views.insert(format!("{}.{bare}", earlier[0]));
        }
        return;
    }
    let source = view_identity(name, item.scope, declared);
    if source.starts_with("pg_temp.") {
        return;
    }
    if item.source_proven || item.dest_fresh {
        if views.remove(&dest) || !if_exists {
            views.insert(source);
        }
    } else if !item.source_known_non_view && views.contains(&dest) {
        insert_guarded_source(views, ordered_views, &source, &bare, item.source_maybe_non_view);
    }
}

fn insert_guarded_source(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    source: &str,
    bare: &str,
    maybe_non_view: bool,
) {
    if !maybe_non_view {
        views.insert(source.to_owned());
        return;
    }
    views.insert(bare.to_owned());
    if bare != source {
        let schema = &source[..source.len() - bare.len() - 1];
        ordered_views.entry(bare.to_owned()).or_default().push(schema.to_owned());
    }
}

fn downgrade_snapshot_view(
    views: &mut BTreeSet<String>,
    ordered_views: &mut BTreeMap<String, Vec<String>>,
    view: &no_mistakes_postgres_sql::schema_state::SqlSchemaCreateView,
    key: &str,
) {
    let bare = relation_part_key(&view.name.name);
    let existing = if views.contains(key) {
        Some(key.to_owned())
    } else if relation_suffix_key(key) == key {
        unique_suffix_match(views, key)
    } else {
        None
    };
    if let Some(found) = existing {
        views.remove(&found);
        views.insert(bare.clone());
        if let Some(schema) = found.strip_suffix(&format!(".{bare}")) {
            let entry = ordered_views.entry(bare).or_default();
            if !entry.iter().any(|s| s == schema) {
                entry.push(schema.to_owned());
            }
        }
    }
}

pub(super) fn unique_suffix_match(views: &BTreeSet<String>, bare: &str) -> Option<String> {
    let mut matches = views
        .iter()
        .filter(|existing| !existing.starts_with("pg_temp.") && relation_suffix_key(existing) == bare);
    match (matches.next(), matches.next()) {
        (Some(found), None) => Some(found.clone()),
        _ => None,
    }
}
