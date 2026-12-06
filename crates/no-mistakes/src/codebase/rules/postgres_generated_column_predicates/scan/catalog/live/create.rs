use super::{column_map, LiveEntry};
use crate::codebase::postgres::idents::{
    relation_part_key, relation_suffix_key, resolve_live_relation_key,
};
use crate::codebase::postgres::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(super) fn apply(tables: &mut BTreeMap<String, LiveEntry>, event: &SqlTableSchemaEvent) {
    let SqlTableSchemaEvent::Create {
        table,
        relation_key,
        unqualified_table,
        temporary,
        creation_namespace,
        if_not_exists,
        columns,
        ..
    } = event
    else {
        return;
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
        let legacy_public_match = matches!(
            creation_namespace,
            SqlCreationNamespace::Ambient | SqlCreationNamespace::Unresolved
        ) && schema.is_none()
            && if key == base {
                tables.contains_key(&format!("public.{key}"))
            } else {
                key == format!("public.{base}") && tables.contains_key(&base)
            };
        let ordered_first_match = matches!(
            creation_namespace,
            SqlCreationNamespace::Ordered(schemas)
                if schemas
                    .first()
                    .is_some_and(|first| tables.contains_key(&format!("{first}.{key}")))
        );
        if tables.contains_key(&key) || legacy_public_match || ordered_first_match {
            return;
        }
    }
    let can_qualify = relation_suffix_key(&key) == key;
    tables.insert(
        key,
        LiveEntry {
            display: table.clone(),
            columns: column_map(columns),
            can_qualify,
            created_unqualified: schema.is_some(),
        },
    );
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
    let resolved = resolve_live_relation_key(
        &keys,
        |base| tables.get(base).is_some_and(|table| table.can_qualify),
        key,
        unqualified,
    )?;
    if resolved != key && relation_suffix_key(key) != key {
        if let Some(mut entry) = tables.remove(&resolved) {
            if key == format!("public.{resolved}") {
                entry.created_unqualified = true;
            }
            tables.insert(key.to_owned(), entry);
            return Some(key.to_owned());
        }
    }
    Some(resolved)
}

pub(super) fn mutation_target<'a>(
    tables: &BTreeMap<String, LiveEntry>,
    scope: Option<&SqlCreationNamespace>,
    key: &'a str,
) -> Option<Cow<'a, str>> {
    SqlCreationNamespace::mutation_key(scope, key, None, |key| tables.contains_key(key))
}
