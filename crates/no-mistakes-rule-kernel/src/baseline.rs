//! Shared baseline ratchet format, validation, and lookup for metric rules.

mod io;

pub use io::{
    parse_baseline_json, read_baseline_file, read_baseline_with, relative_baseline_path,
    relative_baseline_slash_path, relative_glob_path,
};

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const BASELINE_VERSION: u32 = 1;

/// Marker error context for malformed baseline contents (distinct from I/O errors).
#[derive(Debug)]
pub struct InvalidBaseline;

impl std::fmt::Display for InvalidBaseline {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("invalid baseline contents")
    }
}

impl std::error::Error for InvalidBaseline {}

/// One symbol-level ratchet ceiling in a baseline file or inline `exceptions` list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaselineEntry {
    pub file: String,
    pub symbol: String,
    pub max: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Versioned committed baseline document shared across metric rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaselineFile {
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<BaselineEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaselineSource {
    File,
    Inline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedBaselineEntry {
    pub entry: BaselineEntry,
    pub source: BaselineSource,
    /// The position of the entry in the list that holds it.
    pub index: usize,
}

/// Indexed, validated set of baseline ceilings keyed by `(file, symbol)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaselineIndex {
    entries: BTreeMap<(String, String), IndexedBaselineEntry>,
}

impl BaselineIndex {
    pub fn build(
        rule_id: &str,
        file: Option<&BaselineFile>,
        exceptions: &[BaselineEntry],
    ) -> Result<Self> {
        let mut entries = BTreeMap::new();
        if let Some(doc) = file {
            validate_baseline_file(rule_id, doc)?;
            for (index, entry) in doc.entries.iter().enumerate() {
                entries.insert(
                    (entry.file.clone(), entry.symbol.clone()),
                    IndexedBaselineEntry {
                        entry: entry.clone(),
                        source: BaselineSource::File,
                        index,
                    },
                );
            }
        }
        for (index, entry) in exceptions.iter().enumerate() {
            validate_entry(rule_id, entry)?;
            let indexed = IndexedBaselineEntry {
                entry: entry.clone(),
                source: BaselineSource::Inline,
                index,
            };
            insert_unique(rule_id, &mut entries, indexed)?;
        }
        Ok(Self { entries })
    }

    pub fn get(&self, file: &str, symbol: &str) -> Option<&IndexedBaselineEntry> {
        self.entries.get(&(file.to_string(), symbol.to_string()))
    }

    pub fn entries(&self) -> impl Iterator<Item = &IndexedBaselineEntry> {
        self.entries.values()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

fn insert_unique(
    rule_id: &str,
    entries: &mut BTreeMap<(String, String), IndexedBaselineEntry>,
    indexed: IndexedBaselineEntry,
) -> Result<()> {
    let entry = &indexed.entry;
    let key = (entry.file.clone(), entry.symbol.clone());
    ensure!(
        !entries.contains_key(&key),
        "{rule_id}: duplicate baseline entry for `{}` in `{}`",
        entry.symbol,
        entry.file
    );
    entries.insert(key, indexed);
    Ok(())
}

pub fn validate_entry(rule_id: &str, entry: &BaselineEntry) -> Result<()> {
    let normalized = relative_baseline_path(rule_id, "baseline entry `file`", &entry.file)?;
    ensure!(
        normalized.to_string_lossy().replace('\\', "/") == entry.file,
        "{rule_id}: baseline entry `file` must be normalized without leading `./` or redundant `/` (`{}`)",
        entry.file
    );
    ensure!(
        !entry.symbol.trim().is_empty(),
        "{rule_id}: baseline entry `symbol` must not be empty (`{}`)",
        entry.file
    );
    ensure!(
        entry.max >= 1,
        "{rule_id}: baseline entry `max` must be at least 1 (`{}` in `{}`)",
        entry.symbol,
        entry.file
    );
    Ok(())
}

pub fn validate_baseline_file(rule_id: &str, doc: &BaselineFile) -> Result<()> {
    ensure!(
        doc.version == BASELINE_VERSION,
        "{rule_id}: unsupported baseline version {} (expected {BASELINE_VERSION})",
        doc.version
    );
    let mut keys = BTreeSet::new();
    for entry in &doc.entries {
        validate_entry(rule_id, entry)?;
        ensure!(
            keys.insert((entry.file.as_str(), entry.symbol.as_str())),
            "{rule_id}: duplicate baseline entry for `{}` in `{}`",
            entry.symbol,
            entry.file
        );
    }
    Ok(())
}
