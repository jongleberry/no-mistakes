use super::view::{Facts, View};
use crate::codebase::symbols::ImpactWarning;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

mod dotnet;
mod swift;

#[derive(Default)]
pub(super) struct Index {
    proven: FxHashMap<String, BTreeSet<PathBuf>>,
    callers: FxHashMap<String, BTreeSet<PathBuf>>,
    retained: FxHashSet<String>,
}

impl Index {
    pub(super) fn build(view: &View) -> Self {
        let mut index = Self::default();
        match &view.facts {
            Facts::Dotnet(facts) => dotnet::collect(facts, &view.abs_file, &mut index),
            Facts::Swift(facts) => swift::collect(facts, &view.abs_file, &mut index),
            Facts::Lang(..) => {}
        }
        index
    }

    pub(super) fn proven_files(&self, name: &str) -> BTreeSet<PathBuf> {
        self.proven.get(name).cloned().unwrap_or_default()
    }

    pub(super) fn possible_files(&self, name: &str) -> BTreeSet<PathBuf> {
        let proven = self.proven.get(name);
        self.callers
            .get(name)
            .into_iter()
            .flatten()
            .filter(|path| proven.is_none_or(|set| !set.contains(*path)))
            .cloned()
            .collect()
    }

    pub(super) fn may_be_used(&self, name: &str) -> bool {
        self.callers.contains_key(name) || self.retained.contains(name)
    }
}

pub(super) fn split_candidates(
    view: &View,
    symbol: &str,
) -> (BTreeSet<PathBuf>, BTreeSet<PathBuf>) {
    let index = Index::build(view);
    let proven = index.proven_files(symbol);
    let possible = index.possible_files(symbol);
    (proven, possible)
}

pub(super) fn swift_callers(
    view: &View,
    symbol: &str,
    definition: &crate::codebase::symbols::SymbolLocation,
    callers: &mut BTreeMap<PathBuf, usize>,
    possible: &mut BTreeSet<PathBuf>,
    warnings: &mut Vec<ImpactWarning>,
) {
    let Facts::Swift(facts) = &view.facts else {
        return;
    };
    let kind = definition.kind;
    if matches!(kind, "let" | "var") {
        let (proven, inferred) = split_candidates(view, symbol);
        for path in proven {
            callers.entry(path).or_insert(1);
        }
        let mut saw_possible = false;
        for path in inferred {
            if let std::collections::btree_map::Entry::Vacant(entry) = callers.entry(path) {
                possible.insert(entry.key().clone());
                entry.insert(1);
                saw_possible = true;
            }
        }
        if saw_possible {
            warnings.push(ImpactWarning {
                r#type: "implicit-self",
                message: "A bare name in a Swift extension may read this property through implicit self. A local binding can shadow it.".into(),
            });
        }
    }
    if matches!(kind, "function" | "let" | "var")
        && !callers.is_empty()
        && facts
            .declarations
            .get(symbol)
            .is_some_and(|paths| paths.len() > 1)
    {
        possible.extend(callers.keys().cloned());
        warnings.push(ImpactWarning {
                r#type: "ambiguous-member",
                message: "Several Swift files declare this name. A name reference alone cannot establish which member the receiver selects.".into(),
            });
    }
}
