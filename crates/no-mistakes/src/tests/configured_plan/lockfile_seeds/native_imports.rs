use super::{LockfileChangedPackage, NodeId};
use crate::tests::lockfile_changes::native_framework;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::TestFramework;
use no_mistakes::codebase::lockfile::validate::ComposerAutoloadKind;
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
pub(in crate::tests) struct NativeImports {
    // Multiple distributions can share a namespace, and a package can move
    // namespaces across revisions. Join both sides in one pass over modules.
    prefixes: HashMap<String, Vec<usize>>,
    psr0_prefixes: HashMap<String, Vec<usize>>,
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
                let target = match namespace.kind {
                    ComposerAutoloadKind::Psr4 => &mut self.prefixes,
                    ComposerAutoloadKind::Psr0 => &mut self.psr0_prefixes,
                };
                target
                    .entry(format!("php:{}", namespace.prefix))
                    .or_default()
                    .push(index);
            }
        }
        true
    }

    pub(super) fn is_empty(&self) -> bool {
        self.prefixes.is_empty() && self.psr0_prefixes.is_empty()
    }

    pub(super) fn record(&mut self, node: &NodeId, specifier: &str) -> bool {
        if self.is_empty() {
            return false;
        }
        let is_php = specifier.starts_with("php:");
        if is_php {
            // PSR-0 prefixes match underscore-separated class names with or without
            // a trailing `_`, e.g. `Legacy_` in `Legacy_Client` and `Ember` in `Ember_Config`.
            // Keep PSR-0 separate so PSR-4 prefixes never widen across `_`.
            let class_start = specifier.rfind('.').map_or(4, |dot| dot + 1);
            for (rel_offset, _) in specifier[class_start..].match_indices('_') {
                let offset = class_start + rel_offset;
                self.record_psr0_prefix(node, &specifier[..offset]);
                self.record_psr0_prefix(node, &specifier[..=offset]);
            }
        } else if !specifier.starts_with("python:") {
            return false;
        }
        let mut prefix = specifier;
        loop {
            let key = prefix
                .strip_prefix("python:")
                .map(|name| format!("python:{}", normalized(name)));
            let lookup = key.as_deref().unwrap_or(prefix);
            self.record_prefix(node, lookup);
            if is_php {
                self.record_psr0_prefix(node, lookup);
            }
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

    fn record_psr0_prefix(&mut self, node: &NodeId, prefix: &str) {
        if let Some(indices) = self.psr0_prefixes.get(prefix) {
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
