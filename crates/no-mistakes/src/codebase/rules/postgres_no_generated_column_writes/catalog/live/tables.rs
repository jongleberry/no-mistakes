use super::LiveTable;
use crate::codebase::postgres::idents::{relation_suffix_key, resolve_live_relation_key};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub(crate) struct LiveTables<'a> {
    pub(in super::super::super) namespace: Option<String>,
    pub(in super::super) relations: BTreeMap<String, LiveTable<'a>>,
}

impl<'a> std::ops::Deref for LiveTables<'a> {
    type Target = BTreeMap<String, LiveTable<'a>>;

    fn deref(&self) -> &Self::Target {
        &self.relations
    }
}

impl std::ops::DerefMut for LiveTables<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.relations
    }
}

pub(super) fn existing_key(
    tables: &LiveTables<'_>,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    let keys: Vec<_> = tables.keys().map(String::as_str).collect();
    if key == relation_suffix_key(key) && !tables.contains_key(&format!("pg_temp.{key}")) {
        let mut visible = tables.iter().filter(|(existing, table)| {
            table.visible_by_bare && relation_suffix_key(existing) == key
        });
        if let Some((existing, _)) = visible.next() {
            if visible.next().is_none() {
                return Some(existing.clone());
            }
        }
    }
    resolve_live_relation_key(
        &keys,
        |base| tables.get(base).is_some_and(|table| table.can_qualify),
        key,
        unqualified,
    )
}

pub(super) fn alter_key(
    tables: &mut LiveTables<'_>,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    let resolved = existing_key(tables, key, unqualified)?;
    if key != relation_suffix_key(key) && resolved == relation_suffix_key(key) {
        let mut table = tables.remove(&resolved)?;
        table.can_qualify = false;
        table.visible_by_bare |= key == format!("public.{resolved}");
        tables.insert(key.to_owned(), table);
        Some(key.to_owned())
    } else {
        Some(resolved)
    }
}
