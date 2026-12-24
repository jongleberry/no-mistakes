//! What the names of one file can hold, as far as SQL text goes.
//!
//! An expression can be SQL unless its shape proves otherwise. Names are
//! resolved after the scan, so declaration order does not matter. Scopes are not
//! told apart: joining same-named bindings only keeps an advisory.

use crate::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;

/// A local name, with the property read from it when there is one.
pub type NameRef = (String, Option<String>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlSummary {
    /// Some part can be SQL by itself.
    pub possible: bool,
    /// Names the rest of the answer depends on.
    pub names: BTreeSet<NameRef>,
}

impl SqlSummary {
    pub fn join(&mut self, other: &Self) {
        self.possible |= other.possible;
        self.names.extend(other.names.iter().cloned());
    }

    /// The same names, each with a property read from it.
    pub fn read_property(&mut self, property: &str) {
        self.names = std::mem::take(&mut self.names)
            .into_iter()
            .map(|(name, member)| (name, member.or_else(|| Some(property.to_owned()))))
            .collect();
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlNames {
    /// Every name the file binds, apart from imports.
    pub summaries: FxHashMap<String, SqlSummary>,
    pub imports: FxHashSet<String>,
    /// The static side of each class, which only a property read reaches.
    pub statics: FxHashMap<String, SqlSummary>,
    /// The export facts leave enums out, so an importer looks for one here.
    pub exported_enums: FxHashSet<String>,
}

impl SqlNames {
    /// Follows the file's own names. What is left in `names` is imported, and
    /// only the file that exports it can answer. An executor is never SQL.
    pub fn open(&self, start: &SqlSummary, is_executor: impl Fn(&str) -> bool) -> SqlSummary {
        let mut open = SqlSummary {
            possible: start.possible,
            names: BTreeSet::new(),
        };
        let mut pending: Vec<NameRef> = start.names.iter().cloned().collect();
        let mut seen = FxHashSet::default();
        while let Some(entry) = pending.pop() {
            let name = entry.0.as_str();
            if !seen.insert(entry.clone()) || is_executor(name) {
                continue;
            }
            let imported = self.imports.contains(name);
            if imported {
                open.names.insert(entry.clone());
            }
            let bound = self.summaries.get(name);
            let statics = entry.1.as_ref().and_then(|_| self.statics.get(name));
            for summary in bound.into_iter().chain(statics) {
                open.possible |= summary.possible;
                let mut next = summary.clone();
                // An alias of what a property was read from is read the same way.
                if let Some(property) = &entry.1 {
                    next.read_property(property);
                }
                pending.extend(next.names);
            }
            if bound.is_none() && !imported && !matches!(name, "undefined" | "NaN" | "Infinity") {
                // A global or a binding the scan does not read.
                open.possible = true;
            }
        }
        open
    }
}
