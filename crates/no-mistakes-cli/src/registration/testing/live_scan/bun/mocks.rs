use super::coverage::Coverage;
use super::preload::Order;
use super::{DepGraph, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallTarget;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) struct Cuts {
    pub(super) setup: std::sync::Arc<super::loads::Modules>,
    pub(super) local_modules: Option<super::loads::Modules>,
    pub(super) bodies: super::BTreeMap<PathBuf, Vec<super::NodeId>>,
    pub preloads: Vec<PathBuf>,
    pub blocked: Vec<PathBuf>,
    pub sites: Vec<u32>,
    // No target to project, e.g. a missing preload. Other gaps are scoped.
    pub gap: bool,
    pub(super) conditional: BTreeSet<PathBuf>,
    pub(super) opaque: BTreeSet<PathBuf>,
    pub(super) uncertain_sites: BTreeSet<u32>,
    pub(super) probe: bool,
    pub(super) windows: std::sync::Arc<super::BTreeMap<Target, super::preload::Window>>,
    pub(super) replacements: super::helpers::Replacements,
}

// None tracks module timing when the called export has no named replacement.
pub(super) type Target = (PathBuf, Option<String>);

pub(super) fn key<V>(map: &super::BTreeMap<Target, V>, path: &Path, export: &str) -> Target {
    let mut key = (path.to_owned(), Some(export.to_owned()));
    if !map.contains_key(&key) {
        key.1 = None;
    }
    key
}

pub(super) type Resolve<'a> = dyn Fn(&[String], &Path) -> HashSet<PathBuf> + 'a;

#[derive(PartialEq, Eq)]
pub(super) enum PreloadCall {
    Original,
    Replaced,
    Unknown,
}

impl Cuts {
    pub(super) fn preload_call(&self, path: &Path, export: &str) -> PreloadCall {
        if self.conditional.contains(path) || self.opaque.contains(path) {
            return PreloadCall::Unknown;
        }
        if self
            .windows
            .contains_key(&(path.to_owned(), Some(export.to_owned())))
        {
            return PreloadCall::Replaced;
        }
        // Bun keeps omitted exports of an already initialized module.
        if self.setup_modules().contains(path) {
            PreloadCall::Original
        } else {
            PreloadCall::Unknown
        }
    }

    pub(super) fn for_test(
        &self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        resolve: &Resolve<'_>,
    ) -> Self {
        let mut cuts = self.clone();
        cuts.gap |= !test.bun.unread.is_empty();
        if test.bun.factories.is_empty() && cuts.blocked.is_empty() {
            return cuts;
        }
        if !test.bun.registrations.is_empty() {
            cuts.local_modules =
                Some(self.modules(file, test, graph, &|names| resolve(names, file)));
        }
        cuts.local(file, test, graph, &|names| resolve(names, file));
        cuts
    }

    fn local(
        &mut self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        targets: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) {
        let bodies = self.factory_bodies(file, test, graph, targets);
        for site in graph.call_sites_in_file(file) {
            if let Some((_, uncertain)) =
                bodies.iter().find(|(body, _)| body.contains(&site.offset))
            {
                if *uncertain {
                    self.uncertain_sites.insert(site.offset);
                }
                self.sites.push(site.offset);
                continue;
            }
            let ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                ..
            } = &site.target
            else {
                continue;
            };
            let paths = targets(std::slice::from_ref(specifier));
            let preload = self
                .blocked
                .iter()
                .filter(|path| paths.contains(*path))
                .map(|path| self.preload_call(path, export_path))
                .reduce(|a, b| if a == b { a } else { PreloadCall::Unknown });
            let keys: Vec<_> = paths
                .iter()
                .map(|path| key(&self.replacements, path, export_path))
                .collect();
            let mut uncertain = preload == Some(PreloadCall::Unknown);
            let mut covered = true;
            for pos in super::preload::positions(test, specifier, &site.offset) {
                let active = Coverage::at(test, pos, targets);
                if let Some(node) = &site.target_node {
                    for (target, replacement) in &mut self.replacements {
                        replacement.record(
                            node,
                            active.local_order(target, &self.blocked),
                            active.opaque(target),
                        );
                    }
                }
                // A local opaque mock can also change a preloaded replacement.
                if matches!(preload, Some(PreloadCall::Replaced | PreloadCall::Unknown)) {
                    uncertain |= keys.iter().any(|k| active.opaque(k));
                    continue;
                }
                uncertain |= !keys
                    .iter()
                    .any(|k| active.local_order(k, &self.blocked) == Order::After);
                // An unread registration must not hide an external enumerator.
                covered &= keys
                    .iter()
                    .any(|k| active.local_order(k, &self.blocked) != Order::Before)
                    && (active.resolved() || site.target_node.is_some());
            }
            if covered {
                if uncertain {
                    self.uncertain_sites.insert(site.offset);
                }
                self.sites.push(site.offset);
            }
        }
    }
}
