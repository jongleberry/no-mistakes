use super::super::literal_sql::LiteralSql;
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
    Connection,
    DataSource,
    Transaction,
    UnknownPostgres,
    Declared,
    Command(CommandState),
    Unproven(EmbeddedSqlReceiverEvidence),
}

impl Binding {
    pub(super) fn resolved(&self) -> Option<Self> {
        (!matches!(self, Self::Declared)).then(|| self.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CommandState {
    pub(super) creation: usize,
    pub(super) sql: Option<LiteralSql>,
    pub(super) has_connection: bool,
    pub(super) transaction_valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NpgsqlType {
    Connection,
    DataSource,
    Builder,
    Command,
    Transaction,
}

#[derive(Clone, Default)]
pub(super) struct UsingScope {
    pub(super) has_npgsql: bool,
    pub(super) namespace_aliases: BTreeSet<String>,
    pub(super) type_aliases: BTreeMap<String, NpgsqlType>,
    pub(super) shadowed_types: BTreeSet<String>,
}

impl UsingScope {
    pub(super) fn record_using(&mut self, node: Node<'_>, source: &str) {
        let mut cursor = node.walk();
        if node
            .children(&mut cursor)
            .any(|child| child.kind() == "static")
        {
            return;
        }
        let alias = node
            .child_by_field_name("name")
            .and_then(|name| source.get(name.byte_range()))
            .map(clean_ident);
        let mut target_cursor = node.walk();
        let Some(target_node) = node
            .named_children(&mut target_cursor)
            .filter(|child| !child.is_extra())
            .last()
        else {
            return;
        };
        let target = normalize_type(source.get(target_node.byte_range()).unwrap_or_default());
        let stripped = target.strip_prefix("global::").unwrap_or(&target);
        match alias {
            None => {
                if stripped == "Npgsql" {
                    self.has_npgsql = true;
                }
            }
            Some(local) => {
                self.namespace_aliases.remove(local);
                self.type_aliases.remove(local);
                if stripped == "Npgsql" {
                    self.namespace_aliases.insert(local.to_owned());
                } else if let Some(kind) = qualified_npgsql_type(stripped) {
                    self.type_aliases.insert(local.to_owned(), kind);
                }
            }
        }
    }

    pub(super) fn record_shadowed_type(&mut self, name: &str) {
        let clean = clean_ident(name);
        if !clean.is_empty() {
            self.shadowed_types.insert(clean.to_owned());
            self.namespace_aliases.remove(clean);
            self.type_aliases.remove(clean);
        }
    }

    pub(super) fn resolve_type(&self, raw: &str) -> Option<NpgsqlType> {
        let normalized = normalize_type(raw);
        let name = normalized.trim_end_matches('?');
        if let Some(rest) = name.strip_prefix("global::") {
            return qualified_npgsql_type(rest);
        }
        if let Some((head, tail)) = name.split_once('.') {
            let head = clean_ident(head);
            if head == "Npgsql" && !self.shadowed_types.contains("Npgsql") {
                return npgsql_type_by_name(clean_ident(tail));
            }
            if self.namespace_aliases.contains(head) {
                return npgsql_type_by_name(clean_ident(tail));
            }
            return None;
        }
        let ident = clean_ident(name);
        if self.shadowed_types.contains(ident) {
            return None;
        }
        if let Some(kind) = self.type_aliases.get(ident).copied() {
            return Some(kind);
        }
        if self.has_npgsql {
            return npgsql_type_by_name(ident);
        }
        None
    }
}

pub(super) fn clean_ident(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed.strip_prefix('@').unwrap_or(trimmed)
}

pub(super) fn annotation_binding(raw: &str, usings: &UsingScope) -> Option<Binding> {
    match usings.resolve_type(raw) {
        Some(NpgsqlType::Connection) => Some(Binding::Connection),
        Some(NpgsqlType::DataSource) => Some(Binding::DataSource),
        Some(NpgsqlType::Builder) => Some(Binding::UnknownPostgres),
        Some(NpgsqlType::Transaction) => Some(Binding::Transaction),
        Some(NpgsqlType::Command) => Some(Binding::UnknownPostgres),
        None => None,
    }
}

pub(super) fn merge_annotation(
    binding: Option<Binding>,
    raw: Option<&str>,
    usings: &UsingScope,
) -> Option<Binding> {
    let Some(raw) = raw else {
        return binding;
    };
    match binding {
        Some(Binding::Unproven(mut evidence)) => {
            if let Some(annotated) = annotation_binding(raw, usings) {
                return Some(annotated);
            }
            evidence.insert_type(&type_tail(raw));
            Some(Binding::Unproven(evidence))
        }
        Some(binding) => Some(binding),
        None => annotation_binding(raw, usings),
    }
}

pub(super) fn type_tail(raw: &str) -> String {
    let normalized = normalize_type(raw);
    let base = normalized.split('<').next().unwrap_or_default();
    let base = base.strip_prefix("global::").unwrap_or(base);
    let base = base.trim_end_matches(['?', '[', ']']);
    clean_ident(base.rsplit('.').next().unwrap_or_default()).to_owned()
}

fn normalize_type(raw: &str) -> String {
    raw.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn qualified_npgsql_type(path: &str) -> Option<NpgsqlType> {
    let tail = path.strip_prefix("Npgsql.")?;
    npgsql_type_by_name(clean_ident(tail))
}

fn npgsql_type_by_name(name: &str) -> Option<NpgsqlType> {
    match name {
        "NpgsqlConnection" => Some(NpgsqlType::Connection),
        "NpgsqlDataSource" => Some(NpgsqlType::DataSource),
        "NpgsqlDataSourceBuilder" | "NpgsqlSlimDataSourceBuilder" => Some(NpgsqlType::Builder),
        "NpgsqlCommand" => Some(NpgsqlType::Command),
        "NpgsqlTransaction" => Some(NpgsqlType::Transaction),
        _ => None,
    }
}
