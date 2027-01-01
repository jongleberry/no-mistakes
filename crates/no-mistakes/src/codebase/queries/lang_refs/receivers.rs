use super::view::{Facts, View};
use crate::codebase::symbols::ImpactWarning;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

mod dotnet;

#[derive(Default)]
pub(super) struct Index {
    callers: HashMap<String, BTreeSet<PathBuf>>,
    retained: HashSet<String>,
}

impl Index {
    pub(super) fn build(view: &View) -> Self {
        let mut index = Self::default();
        match &view.facts {
            Facts::Dotnet(facts) => dotnet::collect(facts, &view.abs_file, &mut index),
            Facts::Swift(facts) => {
                let target = &facts.files[&view.abs_file];
                let mut properties = HashMap::<&str, HashSet<&str>>::new();
                for (owner, name) in &target.property_owners {
                    properties.entry(owner).or_default().insert(name);
                }
                for (owner, names) in properties {
                    // The declaration index stores simple names. Check the full
                    // type chain after lookup, allowing the declaring module.
                    let simple = owner.rsplit('.').next().unwrap_or(owner);
                    for path in view.reference_files(simple) {
                        for (ty, reads) in &facts.files[&path].extension_reads {
                            let qualified = ty.split_once('.').is_some_and(|(module, rest)| {
                                Some(module) == target.target.as_deref() && rest == owner
                            });
                            if ty == owner || qualified {
                                for name in reads.iter().filter(|n| names.contains(n.as_str())) {
                                    index
                                        .callers
                                        .entry(name.clone())
                                        .or_default()
                                        .insert(path.clone());
                                }
                            }
                        }
                    }
                }
            }
            Facts::Lang(..) => {}
        }
        index
    }

    pub(super) fn may_be_used(&self, name: &str) -> bool {
        self.callers.contains_key(name) || self.retained.contains(name)
    }
}

pub(super) fn candidates(view: &View, symbol: &str) -> BTreeSet<PathBuf> {
    Index::build(view)
        .callers
        .remove(symbol)
        .unwrap_or_default()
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
        for path in candidates(view, symbol) {
            if let std::collections::btree_map::Entry::Vacant(entry) = callers.entry(path) {
                possible.insert(entry.key().clone());
                entry.insert(1);
            }
        }
        if !possible.is_empty() {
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
