mod allow;
pub use allow::{canonical_key, mark_used};
mod table_key;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[derive(Debug)]
pub struct MissingCatalogPath(String);

impl MissingCatalogPath {
    pub fn new(message: String) -> Self {
        Self(message)
    }
}

impl fmt::Display for MissingCatalogPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for MissingCatalogPath {}

pub fn require_catalog_path(rule_id: &str, path: &str) -> Result<()> {
    if path.trim().is_empty() {
        return Err(
            MissingCatalogPath(format!("{rule_id} option schemaCatalogPath: required")).into(),
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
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
}

impl AllowList {
    pub fn contains(&self, object: &str) -> bool {
        self.matching_entries([object]).any(|matched| matched)
    }

    pub fn matching_entries<'a, const N: usize>(
        &'a self,
        objects: [&'a str; N],
    ) -> impl Iterator<Item = bool> + 'a {
        let targets = objects.map(canonical_key);
        self.keys
            .iter()
            .zip(&self.ambiguous_columns)
            .map(move |(key, ambiguous)| !ambiguous && targets.contains(key))
    }

    pub fn entry_keys(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.keys.iter().map(String::as_str).enumerate()
    }

    pub fn entry_objects(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (index, entry.object.as_str()))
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
            keys,
            rule_id: rule_id.to_string(),
            entries,
        })
    }
}

fn slash_normalize(path: &str) -> String {
    path.replace('\\', "/")
}
