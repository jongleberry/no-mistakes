use super::{LockfileChangedPackage, NodeId};
use crate::tests::lockfile_changes::native_framework;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::TestFramework;
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
pub(in crate::tests) struct NativeImports {
    // Multiple distributions can share a namespace, and a package can move
    // namespaces across revisions. Join both sides in one pass over modules.
    prefixes: HashMap<String, Vec<usize>>,
    packages: HashMap<String, HashMap<String, usize>>,
    matches: Vec<BTreeSet<NodeId>>,
}

impl NativeImports {
    pub(super) fn add(
        &mut self,
        prepared: &PreparedTestPlanRequest,
        change: &LockfileChangedPackage,
    ) -> bool {
        let Some(owner) = native_framework(&change.lockfile_rel) else {
            return false;
        };
        let index = self.matches.len();
        self.matches.push(BTreeSet::new());
        self.packages
            .entry(change.lockfile_rel.clone())
            .or_default()
            .insert(change.package_name.clone(), index);
        if owner == TestFramework::Python {
            self.prefixes
                .entry(format!("python:{}", normalized(&change.package_name)))
                .or_default()
                .push(index);
        } else if let Some(namespaces) = prepared
            .lockfile_analysis
            .namespaces
            .get(&prepared.root.join(&change.lockfile_rel))
            .and_then(|packages| packages.get(&change.package_name))
        {
            for namespace in namespaces {
                self.prefixes
                    .entry(format!("php:{namespace}"))
                    .or_default()
                    .push(index);
            }
        }
        true
    }

    pub(super) fn is_empty(&self) -> bool {
        self.prefixes.is_empty()
    }

    pub(super) fn record(&mut self, node: &NodeId, specifier: &str) -> bool {
        if self.is_empty() {
            return false;
        }
        if specifier.starts_with("php:") {
            // PSR-0 class prefixes include the separator, e.g. Legacy_ in Legacy_Client.
            for (offset, _) in specifier.match_indices('_') {
                self.record_prefix(node, &specifier[..=offset]);
            }
        } else if !specifier.starts_with("python:") {
            return false;
        }
        let mut prefix = specifier;
        loop {
            let key = prefix
                .strip_prefix("python:")
                .map(|name| format!("python:{}", normalized(name)));
            self.record_prefix(node, key.as_deref().unwrap_or(prefix));
            let Some((parent, _)) = prefix.rsplit_once('.') else {
                break;
            };
            prefix = parent;
        }
        true
    }

    fn record_prefix(&mut self, node: &NodeId, prefix: &str) {
        if let Some(indices) = self.prefixes.get(prefix) {
            for &index in indices {
                self.matches[index].insert(node.clone());
            }
        }
    }

    pub(in crate::tests) fn nodes(
        &self,
        change: &LockfileChangedPackage,
    ) -> Option<&BTreeSet<NodeId>> {
        let index = self
            .packages
            .get(&change.lockfile_rel)?
            .get(&change.package_name)?;
        Some(&self.matches[*index])
    }
}

fn normalized(name: &str) -> String {
    name.split(['-', '_', '.'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase()
}
