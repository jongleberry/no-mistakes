mod allow;
mod catalog_path;
pub use allow::{canonical_key, mark_used};
pub use catalog_path::{require_catalog_path, MissingCatalogPath};
mod table_key;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CatalogObjectRef {
    Table(String),
    Column { table: String, column: String },
    Index { table: String, index: String },
    Trigger { table: String, trigger: String },
    Constraint { table: String, name: String },
    Function(String),
    Enum(String),
    View(String),
    MaterializedView(String),
}

impl fmt::Display for CatalogObjectRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Table(name) => write!(formatter, "table:{name}"),
            Self::Column { table, column } => write!(formatter, "column:{table}.{column}"),
            Self::Index { table, index } => write!(formatter, "index:{table}.{index}"),
            Self::Trigger { table, trigger } => write!(formatter, "trigger:{table}.{trigger}"),
            Self::Constraint { table, name } => write!(formatter, "constraint:{table}.{name}"),
            Self::Function(key) => write!(formatter, "function:{key}"),
            Self::Enum(name) => write!(formatter, "enum:{name}"),
            Self::View(name) => write!(formatter, "view:{name}"),
            Self::MaterializedView(name) => write!(formatter, "materialized-view:{name}"),
        }
    }
}

impl FromStr for CatalogObjectRef {
    type Err = ();

    fn from_str(raw: &str) -> Result<Self, ()> {
        if let Some(rest) = raw.strip_prefix("materialized-view:") {
            return Ok(Self::MaterializedView(non_empty(rest)?));
        }
        let (prefix, rest) = raw.split_once(':').ok_or(())?;
        let object = match prefix {
            "table" => Self::Table(non_empty(rest)?),
            "column" => {
                let (table, column) = pair(rest)?;
                Self::Column { table, column }
            }
            "index" => {
                let (table, index) = pair(rest)?;
                Self::Index { table, index }
            }
            "trigger" => {
                let (table, trigger) = pair(rest)?;
                Self::Trigger { table, trigger }
            }
            "constraint" => {
                let (table, name) = pair(rest)?;
                Self::Constraint { table, name }
            }
            "function" => Self::Function(non_empty(rest)?),
            "enum" => Self::Enum(non_empty(rest)?),
            "view" => Self::View(non_empty(rest)?),
            _ => return Err(()),
        };
        Ok(object)
    }
}

fn non_empty(raw: &str) -> Result<String, ()> {
    (!raw.trim().is_empty()).then(|| raw.to_string()).ok_or(())
}

fn pair(raw: &str) -> Result<(String, String), ()> {
    let (left, right) = raw.rsplit_once('.').ok_or(())?;
    Ok((non_empty(left)?, non_empty(right)?))
}

pub fn catalog_finding(
    rule_id: &str,
    catalog_path: &str,
    object: &CatalogObjectRef,
    text: &str,
) -> RuleFinding {
    let path = slash_normalize(catalog_path);
    let object = object.to_string();
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: rule_id.to_string(),
        file: path.clone(),
        line: 1,
        message: format!("{path}: {object}: {text}"),
        import: None,
        target: Some(object),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowEntry {
    pub object: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct AllowList {
    rule_id: String,
    entries: Vec<AllowEntry>,
    keys: Vec<String>,
    ambiguous_columns: Vec<bool>,
    audit_unused: bool,
    config: ConfigEntries,
}

impl AllowList {
    pub fn bind_catalog_columns(mut self, catalog: &crate::catalog::SchemaCatalog) -> Self {
        self.audit_unused = catalog.can_audit_shape_allowances();
        self.bind_column_candidates(catalog.tables().flat_map(|table| {
            table
                .columns
                .iter()
                .map(|column| (table.name.as_str(), column.name.as_str()))
        }))
    }

    pub fn bind_column_candidates<'a>(
        mut self,
        candidates: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        if self.has_column_selectors() {
            self.ambiguous_columns = table_key::ambiguous_columns(
                self.entries.iter().map(|entry| entry.object.as_str()),
                candidates,
            );
        }
        self
    }

    pub fn with_unused_audit(mut self, audit: bool) -> Self {
        self.audit_unused = audit;
        self
    }

    pub fn contains(&self, object: &str) -> bool {
        self.matching_entries([object]).any(|matched| matched)
    }

    pub fn compile(rule_id: &str, entries: Vec<AllowEntry>) -> Result<Self> {
        let mut seen = BTreeSet::new();
        let mut keys = Vec::with_capacity(entries.len());
        for entry in &entries {
            if entry.reason.trim().is_empty() {
                bail!(
                    "{rule_id} option allow: entry {} needs a reason",
                    entry.object
                );
            }
            let valid = entry.object.strip_prefix("column:").map_or_else(
                || entry.object.parse::<CatalogObjectRef>().is_ok(),
                Self::valid_column_selector,
            );
            if !valid {
                bail!(
                    "{rule_id} option allow: invalid object ref {}",
                    entry.object
                );
            }
            let key = canonical_key(&entry.object);
            if !seen.insert(table_key::duplicate_key(&entry.object, &key)) {
                bail!("{rule_id} option allow: duplicate entry {}", entry.object);
            }
            keys.push(key);
        }
        Ok(Self {
            ambiguous_columns: vec![false; entries.len()],
            audit_unused: true,
            config: ConfigEntries::default(),
            keys,
            rule_id: rule_id.to_string(),
            entries,
        })
    }
}

fn slash_normalize(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(path.as_ref())
}
