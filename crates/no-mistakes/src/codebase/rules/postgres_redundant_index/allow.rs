use super::CompiledOptions;
use crate::codebase::postgres::SqlCreateIndexMetadata;
use no_mistakes_postgres_sql::idents::{
    catalog_name_key, parse_relation_identity, relation_suffix_key, relation_suffix_name,
};
use std::collections::{BTreeMap, BTreeSet};

/// Tables with live indexes in the checked SQL that differ only in case, keyed by
/// their lowercase identity. See docs/rules/postgres-redundant-index.md.
#[derive(Default)]
pub(super) struct CaseGroups(BTreeMap<String, BTreeSet<String>>);

fn fold(identity: &str) -> String {
    identity.replace('"', "").to_lowercase()
}

fn table_identity(index: &SqlCreateIndexMetadata) -> &str {
    index.table_identity.as_deref().unwrap_or(&index.table_name)
}

impl CaseGroups {
    pub(super) fn collect<'a>(indexes: impl Iterator<Item = &'a SqlCreateIndexMetadata>) -> Self {
        let mut groups = BTreeMap::<String, BTreeSet<String>>::new();
        for index in indexes {
            let Some(identity) = index.table_identity.as_deref() else {
                continue;
            };
            groups
                .entry(fold(identity))
                .or_default()
                .insert(identity.to_string());
        }
        groups.retain(|_, members| members.len() > 1);
        Self(groups)
    }

    fn members(&self, table: &str) -> Option<&BTreeSet<String>> {
        self.0.get(&fold(table))
    }

    /// The quoted `table.index` string an entry must use when the table has
    /// case-variant siblings and needs quotes to be told apart from them.
    pub(super) fn allow_target(&self, index: &SqlCreateIndexMetadata, name: &str) -> Option<String> {
        let table = table_identity(index);
        (self.members(table).is_some() && table != index.table_name)
            .then(|| format!("{table}.{name}"))
    }

    pub(super) fn ambiguity_note(&self, index: &SqlCreateIndexMetadata) -> String {
        self.members(table_identity(index)).map_or_else(String::new, |members| {
            format!(
                ". An allowedIndexes entry without quotes is ambiguous here: tables {} differ only in case",
                members.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        })
    }

    pub(super) fn stale_note(&self, entry: &str) -> String {
        let Some(identity) = (!entry.contains('"'))
            .then(|| parse_relation_identity(entry))
            .flatten()
        else {
            return String::new();
        };
        let suffix = relation_suffix_key(&identity);
        let table = identity.strip_suffix(suffix).map(|table| table.trim_end_matches('.'));
        let Some(members) = table.filter(|table| !table.is_empty()).and_then(|t| self.members(t))
        else {
            return String::new();
        };
        let targets = members
            .iter()
            .filter(|member| member.contains('"'))
            .map(|member| format!("{member}.{suffix}"))
            .collect::<Vec<_>>()
            .join(" or ");
        format!(
            " (ambiguous: tables {} differ only in case; write the quoted target, for example {targets})",
            members.iter().cloned().collect::<Vec<_>>().join(", ")
        )
    }
}

impl CompiledOptions {
    pub(super) fn record_allowed_sql_index(
        &self,
        index: &SqlCreateIndexMetadata,
        name: &str,
        key: &str,
        groups: &CaseGroups,
        used: &mut BTreeSet<String>,
    ) -> bool {
        let canonical = table_identity(index);
        let identity = format!("{canonical}.{name}");
        let mut matched = false;
        if let Some(names) = self.sql_allowed_index_names.get(&identity) {
            used.extend(names.iter().cloned());
            matched = true;
        }
        let literal = groups.members(canonical).is_none() || canonical == index.table_name;
        if literal && self.allowed_indexes.contains(key) {
            used.insert(key.into());
            matched = true;
        }
        let raw = relation_suffix_name(name);
        let raw_key = format!("{}.{raw}", index.table_name);
        if literal
            && raw_key != key
            && catalog_name_key(&raw) == name
            && self.allowed_indexes.contains(&raw_key)
        {
            used.insert(raw_key);
            matched = true;
        }
        matched
    }
}
