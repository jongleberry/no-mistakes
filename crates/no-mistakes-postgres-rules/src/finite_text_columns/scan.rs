use super::compile::Compiled;
use super::text::{literal_text, name_text};
use super::RULE_ID;
use no_mistakes_postgres_engine::{
    catalog_finding, CatalogObjectRef, SchemaCatalog, SchemaProvenance,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::BTreeMap;

pub struct Evaluation {
    pub findings: Vec<RuleFinding>,
    pub used_ignore_table_patterns: Vec<bool>,
}

pub(super) struct Seen<'a> {
    pub(super) table: &'a str,
    pub(super) column: &'a str,
    pub(super) data_type: &'a str,
    pub(super) unresolved: Option<&'a SchemaProvenance>,
    pub(super) ignored: bool,
    pub(super) complete_values: bool,
    pub(super) values: Vec<String>,
}

impl Seen<'_> {
    pub(super) fn violates(&self, compiled: &Compiled) -> bool {
        !self.values.is_empty() || compiled.matching_pattern(self.column).is_some()
    }
}

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Evaluation {
    let seen = super::collect::collect(catalog, compiled, false).collect::<Vec<_>>();
    let peers = peer_index(&seen);
    let mut findings = Vec::new();
    let mut deferred = Vec::new();
    let mut used_ignore_table_patterns = vec![false; compiled.ignore.len()];
    for item in &seen {
        if !item.violates(compiled) {
            continue;
        }
        if item.ignored {
            if item.unresolved.is_none() {
                for (used, pattern) in used_ignore_table_patterns.iter_mut().zip(&compiled.ignore) {
                    if pattern.is_match(item.table) {
                        *used = true;
                    }
                }
            }
            continue;
        }
        let object = CatalogObjectRef::Column {
            table: item.table.to_owned(),
            column: item.column.to_owned(),
        };
        if item.unresolved.is_some() {
            deferred.push(object);
            continue;
        }
        if item.values.is_empty() {
            if let Some(pattern) = compiled.matching_pattern(item.column) {
                findings.push(column_finding(
                    catalog,
                    RULE_ID,
                    path,
                    object,
                    item.table,
                    item.column,
                    &name_text(item.data_type, pattern),
                ));
            }
            continue;
        }
        findings.push(column_finding(
            catalog,
            RULE_ID,
            path,
            object,
            item.table,
            item.column,
            &literal_text(item.data_type, &item.values, &peers_for(&peers, item)),
        ));
    }
    if let Some(message) = compiled
        .message
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    {
        for (_, finding) in &mut findings {
            finding.message = format!(
                "{}: {}: {message}",
                finding.file,
                finding.target.as_deref().unwrap_or_default()
            );
        }
    }
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects_with_deferred(path, findings, &deferred);
    sort_findings(&mut findings);
    Evaluation {
        findings,
        used_ignore_table_patterns,
    }
}

fn column_finding(
    catalog: &SchemaCatalog,
    rule: &str,
    path: &str,
    object: CatalogObjectRef,
    table: &str,
    column: &str,
    text: &str,
) -> (CatalogObjectRef, RuleFinding) {
    let mut finding = catalog_finding(rule, path, &object, text);
    finding.line = catalog.column_line(table, column);
    (object, finding)
}

type PeerIndex = BTreeMap<Vec<String>, Vec<(String, String)>>;

fn peer_index(seen: &[Seen<'_>]) -> PeerIndex {
    let mut index: PeerIndex = BTreeMap::new();
    for item in seen.iter().filter(|item| {
        item.unresolved.is_none()
            && !item.ignored
            && item.complete_values
            && !item.values.is_empty()
    }) {
        let mut key = item.values.clone();
        key.sort();
        key.dedup();
        index.entry(key).or_default().push((
            format!("column:{}.{}", item.table, item.column),
            format!("{}.{}", item.table, item.column),
        ));
    }
    for peers in index.values_mut() {
        peers.sort();
    }
    index
}

fn peers_for(index: &PeerIndex, item: &Seen<'_>) -> Vec<String> {
    if !item.complete_values {
        return Vec::new();
    }
    let mut key = item.values.clone();
    key.sort();
    key.dedup();
    index
        .get(&key)
        .into_iter()
        .flatten()
        .filter(|(sort_key, _)| sort_key != &format!("column:{}.{}", item.table, item.column))
        .map(|(_, display)| display.clone())
        .collect()
}
