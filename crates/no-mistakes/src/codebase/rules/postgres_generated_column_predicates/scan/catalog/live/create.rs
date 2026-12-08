use super::{column_map, LiveEntry, QualifyScope};
use crate::codebase::postgres::idents::{
    relation_part_key, relation_suffix_key, resolve_live_relation_key,
};
use crate::codebase::postgres::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::schema_state::SqlQualifiedName;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(super) fn apply(
    tables: &mut BTreeMap<String, LiveEntry>,
    event: &SqlTableSchemaEvent,
) -> Option<String> {
    let SqlTableSchemaEvent::Create {
        table,
        relation_key,
        unqualified_table,
        temporary,
        on_commit_drop,
        creation_namespace,
        if_not_exists,
        columns,
        ..
    } = event
    else {
        return None;
    };
    let unqualified = relation_suffix_key(relation_key) == relation_key;
    let schema = creation_namespace
        .schema(None)
        .filter(|_| unqualified && !temporary);
    let key = if *temporary && !relation_key.starts_with("pg_temp.") {
        format!("pg_temp.{relation_key}")
    } else if let Some(schema) = schema {
        format!("{schema}.{relation_key}")
    } else {
        relation_key.clone()
    };
    if *if_not_exists {
        let base = relation_part_key(unqualified_table);
        let explicit_public_match = key == format!("public.{base}")
            && tables.get(&base).is_some_and(|e| e.qualify_scope.is_ambient());
        let legacy_public_match = matches!(
            creation_namespace,
            SqlCreationNamespace::Ambient | SqlCreationNamespace::Unresolved
        ) && schema.is_none()
            && key == base
            && tables.contains_key(&format!("public.{key}"));
        let ordered_path_match = matches!(
            creation_namespace,
            SqlCreationNamespace::Ordered(schemas)
                if schema.is_none()
                    && key == base
                    && schemas
                        .iter()
                        .any(|candidate| tables.contains_key(&format!("{candidate}.{key}")))
        );
        if tables.contains_key(&key)
            || explicit_public_match
            || legacy_public_match
            || ordered_path_match
        {
            return None;
        }
    }
    let qualify_scope = if relation_suffix_key(&key) != key {
        QualifyScope::None
    } else {
        match creation_namespace {
            SqlCreationNamespace::Ambient => QualifyScope::Any,
            SqlCreationNamespace::Ordered(schemas) => QualifyScope::Ordered(schemas.clone()),
            _ => QualifyScope::None,
        }
    };
    tables.insert(
        key.clone(),
        LiveEntry {
            display: table.clone(),
            columns: column_map(columns),
            qualify_scope,
            created_unqualified: schema.is_some(),
            on_commit_drop: *temporary && *on_commit_drop,
        },
    );
    Some(key)
}

pub(super) fn existing_key(
    tables: &mut BTreeMap<String, LiveEntry>,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    if relation_suffix_key(key) == key {
        let temp = format!("pg_temp.{key}");
        if tables.contains_key(&temp) {
            return Some(temp);
        }
        if tables.contains_key(key) {
            return Some(key.to_owned());
        }
        let mut matches = tables
            .keys()
            .filter(|existing| relation_suffix_key(existing) == key);
        return match (matches.next(), matches.next()) {
            (Some(_), Some(_)) => None,
            (Some(found), None)
                if tables[found].created_unqualified || *found == format!("public.{key}") =>
            {
                Some(found.clone())
            }
            _ => Some(key.to_owned()),
        };
    }
    let keys: Vec<_> = tables.keys().map(String::as_str).collect();
    let suffix = relation_suffix_key(key);
    let target_schema = &key[..key.len() - suffix.len() - 1];
    let resolved = resolve_live_relation_key(
        &keys,
        |base| {
            tables
                .get(base)
                .is_some_and(|table| table.qualify_scope.can_qualify_to(target_schema))
        },
        key,
        unqualified,
    )?;
    if resolved != key && suffix != key {
        if let Some(mut entry) = tables.remove(&resolved) {
            let was_ordered = matches!(entry.qualify_scope, QualifyScope::Ordered(_));
            entry.qualify_scope = QualifyScope::None;
            if was_ordered || key == format!("public.{resolved}") {
                entry.created_unqualified = true;
            }
            tables.insert(key.to_owned(), entry);
            return Some(key.to_owned());
        }
    }
    Some(resolved)
}

pub(super) fn apply_rename(
    tables: &mut BTreeMap<String, LiveEntry>,
    scope: Option<&SqlCreationNamespace>,
    table: &SqlQualifiedName,
    new: &str,
) -> Option<(String, String)> {
    let bare = relation_part_key(&table.name);
    let relation_key = match &table.schema {
        Some(schema) => format!("{}.{bare}", relation_part_key(schema)),
        None => bare,
    };
    let resolved = mutation_target(tables, scope, &relation_key)?.into_owned();
    let src = existing_key(tables, &resolved, &table.name)?;
    let mut entry = tables.remove(&src)?;
    let src_bare = relation_suffix_key(&src);
    let new_bare = relation_part_key(new);
    let dst = format!("{}{new_bare}", &src[..src.len() - src_bare.len()]);
    entry.display = dst.clone();
    tables.insert(dst.clone(), entry);
    Some((src, dst))
}

pub(super) fn mutation_target<'a>(
    tables: &BTreeMap<String, LiveEntry>,
    scope: Option<&SqlCreationNamespace>,
    key: &'a str,
) -> Option<Cow<'a, str>> {
    SqlCreationNamespace::mutation_key(scope, key, None, |key| tables.contains_key(key))
}
