use crate::EmbeddedSqlReceiverEvidence;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(super) type Scope = BTreeMap<String, ScopeEntry>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScopeEntry {
    pub(super) binding: Binding,
    pub(super) stamp: u32,
    pub(super) static_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Binding {
    Client,
    Connection,
    Transaction,
    UnknownPostgres,
    Unproven(EmbeddedSqlReceiverEvidence),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SwiftPgType {
    Client,
    Connection,
    Query,
}

#[derive(Clone, Default)]
pub(super) struct ImportScope {
    pub(super) has_postgres_nio: bool,
    pub(super) imported_symbols: BTreeSet<String>,
    pub(super) shadowed_types: BTreeSet<String>,
}

impl ImportScope {
    pub(super) fn record_import(&mut self, node: Node<'_>, source: &str) {
        let mut cursor = node.walk();
        let Some(ident) = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "identifier")
        else {
            return;
        };
        let raw = normalize_type(source.get(ident.byte_range()).unwrap_or_default());
        if raw == "PostgresNIO" {
            self.has_postgres_nio = true;
        } else if let Some(symbol) = raw.strip_prefix("PostgresNIO.") {
            self.imported_symbols.insert(clean_ident(symbol).to_owned());
        }
    }

    pub(super) fn record_shadowed_type(&mut self, name: &str) {
        let clean = clean_ident(name);
        if !clean.is_empty() {
            self.shadowed_types.insert(clean.to_owned());
        }
    }

    pub(super) fn resolve_type(&self, raw: &str) -> Option<SwiftPgType> {
        let normalized = normalize_type(raw);
        let name = normalized.trim_end_matches(['?', '!']);
        if let Some((head, tail)) = name.split_once('.') {
            if clean_ident(head) == "PostgresNIO" && !self.shadowed_types.contains("PostgresNIO") {
                return swift_pg_type_by_name(clean_ident(tail));
            }
            return None;
        }
        let ident = clean_ident(name);
        if self.shadowed_types.contains(ident) {
            return None;
        }
        if self.has_postgres_nio || self.imported_symbols.contains(ident) {
            return swift_pg_type_by_name(ident);
        }
        None
    }
}

pub(super) fn clean_ident(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or(trimmed)
}

pub(super) fn annotation_binding(raw: &str, imports: &ImportScope) -> Option<Binding> {
    match imports.resolve_type(raw) {
        Some(SwiftPgType::Client) => Some(Binding::Client),
        Some(SwiftPgType::Connection) => Some(Binding::Connection),
        Some(SwiftPgType::Query) | None => None,
    }
}

pub(super) fn merge_annotation(
    binding: Option<Binding>,
    raw: &str,
    imports: &ImportScope,
) -> Option<Binding> {
    match binding {
        Some(Binding::Unproven(mut evidence)) => {
            if let Some(annotated) = annotation_binding(raw, imports) {
                return Some(annotated);
            }
            evidence.insert_type(&type_tail(raw));
            Some(Binding::Unproven(evidence))
        }
        Some(binding) => Some(binding),
        None => annotation_binding(raw, imports),
    }
}

pub(super) fn preserve_assignment_type(
    prior: Option<&ScopeEntry>,
    binding: Option<Binding>,
) -> Option<Binding> {
    let static_type = prior.and_then(|entry| entry.static_type.as_deref());
    match binding {
        Some(Binding::Unproven(mut evidence)) => {
            if matches!(
                prior.map(|entry| &entry.binding),
                Some(binding) if !matches!(binding, Binding::Unproven(_))
            ) {
                return Some(Binding::UnknownPostgres);
            }
            if let Some(raw) = static_type {
                evidence.insert_type(&type_tail(raw));
            }
            Some(Binding::Unproven(evidence))
        }
        Some(binding) => Some(binding),
        None => {
            if matches!(
                prior.map(|entry| &entry.binding),
                Some(binding) if !matches!(binding, Binding::Unproven(_))
            ) {
                return Some(Binding::UnknownPostgres);
            }
            let raw = static_type?;
            let mut retained = EmbeddedSqlReceiverEvidence::default();
            retained.insert_type(&type_tail(raw));
            Some(Binding::Unproven(retained))
        }
    }
}

pub(super) fn type_tail(raw: &str) -> String {
    let normalized = normalize_type(raw);
    let base = normalized.split('<').next().unwrap_or_default();
    let base = base.trim_end_matches(['?', '!']);
    clean_ident(base.rsplit('.').next().unwrap_or_default()).to_owned()
}

fn normalize_type(raw: &str) -> String {
    raw.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn swift_pg_type_by_name(name: &str) -> Option<SwiftPgType> {
    match name {
        "PostgresClient" => Some(SwiftPgType::Client),
        "PostgresConnection" => Some(SwiftPgType::Connection),
        "PostgresQuery" => Some(SwiftPgType::Query),
        _ => None,
    }
}
