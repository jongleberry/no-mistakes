//! Findings about an entry of a rule's own options.
//!
//! The text to change is in the no-mistakes config, so the finding points there
//! and not at the catalog, workflow or source file that the entry names.

use crate::finding::RuleFinding;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

const FALLBACK_FILE: &str = ".no-mistakes.yml";

/// One entry of an option: an item of a list, a key of a mapping, or an item of a list
/// that a list item holds.
#[derive(Clone, Copy, Debug)]
pub enum Entry<'a> {
    Item(usize),
    Key(&'a str),
    Nested {
        index: usize,
        list: &'a str,
        item: usize,
    },
}

impl From<usize> for Entry<'_> {
    fn from(index: usize) -> Self {
        Self::Item(index)
    }
}

type Locate = dyn Fn(&str, Entry<'_>) -> (String, usize) + Send + Sync;

/// Maps `(option, entry)` of one rule application to its config file and line.
///
/// The default is line 1 of `.no-mistakes.yml`, for a config with no loaded path.
#[derive(Clone, Default)]
pub struct ConfigEntries(Option<Arc<Locate>>);

impl fmt::Debug for ConfigEntries {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ConfigEntries")
    }
}

impl ConfigEntries {
    pub fn new(
        locate: impl Fn(&str, Entry<'_>) -> (String, usize) + Send + Sync + 'static,
    ) -> Self {
        Self(Some(Arc::new(locate)))
    }

    /// The config file and line of one entry of the option `option`.
    pub fn location(&self, option: &str, entry: Entry<'_>) -> (String, usize) {
        self.0.as_ref().map_or_else(
            || (FALLBACK_FILE.to_string(), 1),
            |locate| locate(option, entry),
        )
    }

    /// A finding on one entry of the option `option`.
    pub fn finding<'a>(
        &self,
        rule_id: &str,
        (option, entry): (&str, impl Into<Entry<'a>>),
        message: String,
        target: String,
    ) -> RuleFinding {
        let (file, line) = self.location(option, entry.into());
        RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: rule_id.to_string(),
            file,
            line,
            message,
            import: None,
            target: Some(target),
        }
    }

    /// An entry that no longer excuses anything.
    pub fn stale(&self, rule_id: &str, option: &str, index: usize, entry: &str) -> RuleFinding {
        self.finding(
            rule_id,
            (option, index),
            stale_message(rule_id, option, entry),
            entry.to_string(),
        )
    }
}

pub fn stale_message(rule_id: &str, option: &str, entry: &str) -> String {
    format!("stale {rule_id} {option} entry: {entry}; nothing needs it, so remove the entry")
}

/// Each distinct entry with its index in the option list; the first of equal entries counts.
pub fn entry_indexes(entries: &[String]) -> BTreeMap<String, usize> {
    let mut indexes = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        indexes.entry(entry.clone()).or_insert(index);
    }
    indexes
}

#[cfg(test)]
mod tests;
