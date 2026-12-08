mod ordered;
use super::baseline::Annotated;
use super::{relation_part_key, relation_suffix_key, LiveTables};
use no_mistakes_postgres_sql::schema_state::SqlQualifiedName;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeSet;

pub(super) fn rewind_bare_rename(
    views: &mut BTreeSet<String>,
    item: &Annotated<'_>,
    source: &str,
    bare: &str,
    new_bare: &str,
    if_exists: bool,
) -> Option<()> {
    let schemas: Vec<String> = if !item.fresh_dest_schemas.is_empty() {
        item.fresh_dest_schemas.clone()
    } else if matches!(item.scope, Some(SqlCreationNamespace::Ordered(_))) {
        ordered_schemas(item.scope)
    } else if item.source_proven || item.dest_fresh {
        let matching: Vec<_> = views
            .iter()
            .filter(|e| !e.starts_with("pg_temp.") && relation_suffix_key(e) == new_bare)
            .cloned()
            .collect();
        if matching.len() > 1 && !views.contains(new_bare) {
            mark_ambiguous(views, matching, source, new_bare);
            return Some(());
        }
        return None;
    } else {
        return None;
    };
    let in_views: Vec<_> = schemas
        .into_iter()
        .map(|s| (format!("{s}.{bare}"), format!("{s}.{new_bare}")))
        .filter(|(_, dest)| views.contains(dest))
        .collect();
    if in_views.len() == 1 {
        let (src_key, dest_key) = &in_views[0];
        if item.source_proven || item.dest_fresh {
            views.remove(dest_key);
            views.insert(src_key.clone());
        } else if !item.source_known_non_view {
            views.insert(src_key.clone());
        }
    } else if in_views.len() > 1 && (item.source_proven || item.dest_fresh) {
        let dests = in_views.into_iter().map(|(_, d)| d).collect();
        mark_ambiguous(views, dests, source, new_bare);
    } else if in_views.is_empty() && (item.source_proven || item.dest_fresh) && !if_exists {
        views.insert(source.to_owned());
    }
    Some(())
}

fn mark_ambiguous(views: &mut BTreeSet<String>, dests: Vec<String>, source: &str, new_bare: &str) {
    for dest in dests {
        views.remove(&dest);
    }
    views.insert(new_bare.to_owned());
    views.insert(source.to_owned());
}

pub(in super::super) fn ordered_schemas(scope: Option<&SqlCreationNamespace>) -> Vec<String> {
    let Some(SqlCreationNamespace::Ordered(schemas)) = scope else {
        return Vec::new();
    };
    schemas
        .iter()
        .filter(|s| s.as_str() != "pg_temp")
        .cloned()
        .collect()
}

pub(super) enum ViewRemoval {
    Definite(String),
    Possible { matched: Vec<String>, exhausted: bool },
}

pub(super) fn merge_possible_view(tables: &mut LiveTables<'_>, bare: &str, schemas: &[String]) {
    if tables.occupied_views.contains(bare) && !tables.ordered_view_schemas.contains_key(bare) {
        return;
    }
    tables.occupied_views.insert(bare.to_owned());
    let entry = tables.ordered_view_schemas.entry(bare.to_owned()).or_default();
    for schema in schemas {
        if !entry.contains(schema) {
            entry.push(schema.clone());
        }
    }
}

pub(super) fn remove_view(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    name: &SqlQualifiedName,
) -> Option<ViewRemoval> {
    let bare = relation_part_key(&name.name);
    if let Some(schema) = &name.schema {
        return remove_qualified_view(tables, &relation_part_key(schema), &bare);
    }
    if let SqlCreationNamespace::Ordered(schemas) = scope.unwrap_or(&SqlCreationNamespace::Ambient) {
        return ordered::remove_ordered(tables, schemas, &bare);
    }
    if let Some(key) = existing_view_key(tables, scope, name) {
        tables.occupied_views.remove(&key);
        tables.ordered_view_schemas.remove(&key);
        return Some(ViewRemoval::Definite(key));
    }
    remove_possible_unqualified_view(tables, scope, &bare)
}

fn remove_qualified_view(
    tables: &mut LiveTables<'_>,
    schema_key: &str,
    bare: &str,
) -> Option<ViewRemoval> {
    let key = format!("{schema_key}.{bare}");
    if tables.occupied_views.remove(&key) {
        return Some(ViewRemoval::Definite(key));
    }
    let schemas = tables.ordered_view_schemas.get_mut(bare)?;
    if !schemas.iter().any(|s| s == schema_key) {
        return None;
    }
    schemas.retain(|s| s != schema_key);
    let exhausted = schemas.is_empty();
    if exhausted {
        tables.occupied_views.remove(bare);
        tables.ordered_view_schemas.remove(bare);
    }
    Some(ViewRemoval::Possible {
        matched: vec![schema_key.to_owned()],
        exhausted,
    })
}

fn remove_possible_unqualified_view(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    bare: &str,
) -> Option<ViewRemoval> {
    if !tables.occupied_views.contains(bare) {
        return None;
    }
    let effective = scope.unwrap_or(&SqlCreationNamespace::Ambient);
    let Some(view_schemas) = tables.ordered_view_schemas.get_mut(bare) else {
        return matches!(effective, SqlCreationNamespace::Ambient).then(|| {
            tables.occupied_views.remove(bare);
            ViewRemoval::Definite(bare.to_owned())
        });
    };
    let (matched, remaining): (Vec<String>, Vec<String>) = match effective {
        SqlCreationNamespace::Ambient => (std::mem::take(view_schemas), Vec::new()),
        SqlCreationNamespace::Single(s) => view_schemas.iter().cloned().partition(|c| c == s),
        SqlCreationNamespace::Ordered(_) | SqlCreationNamespace::Unresolved => return None,
    };
    if matched.is_empty() {
        return None;
    }
    let exhausted = remaining.is_empty();
    if exhausted {
        tables.occupied_views.remove(bare);
        tables.ordered_view_schemas.remove(bare);
    } else {
        *view_schemas = remaining;
    }
    Some(ViewRemoval::Possible { matched, exhausted })
}

pub(super) fn existing_view_key(
    tables: &LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    name: &SqlQualifiedName,
) -> Option<String> {
    let bare = relation_part_key(&name.name);
    let effective = scope.unwrap_or(&SqlCreationNamespace::Ambient);
    if let Some(key) = SqlCreationNamespace::mutation_key(
        Some(effective),
        &bare,
        tables.namespace.as_deref(),
        |candidate| tables.occupied_views.contains(candidate),
    ) {
        if tables.occupied_views.contains(key.as_ref()) {
            return Some(key.into_owned());
        }
    }
    if !matches!(effective, SqlCreationNamespace::Ambient) || tables.namespace.is_some() {
        return None;
    }
    let mut matches = tables
        .occupied_views
        .iter()
        .filter(|existing| !existing.starts_with("pg_temp.") && relation_suffix_key(existing) == bare);
    match (matches.next(), matches.next()) {
        (Some(found), None) => Some(found.clone()),
        _ => None,
    }
}
