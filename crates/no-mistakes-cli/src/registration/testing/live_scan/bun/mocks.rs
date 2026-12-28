use super::{DepGraph, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallTarget;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) struct Cuts {
    pub preloads: Vec<PathBuf>,
    pub blocked: Vec<PathBuf>,
    pub sites: Vec<u32>,
    // No target to project, e.g. a missing preload. Other gaps are scoped.
    pub gap: bool,
    pub(super) conditional: BTreeSet<PathBuf>,
    pub(super) opaque: BTreeSet<PathBuf>,
    pub(super) uncertain_sites: BTreeSet<u32>,
    pub(super) probe: bool,
    pub(super) windows: std::sync::Arc<super::BTreeMap<PathBuf, super::preload::Window>>,
    pub(super) replacements: super::helpers::Replacements,
}

pub(super) type Resolve<'a> = dyn Fn(&[String], &Path) -> HashSet<PathBuf> + 'a;

impl Cuts {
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
        cuts.local(file, test, graph, &|names| resolve(names, file));
        cuts
    }

    fn factory_bodies(
        &mut self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        targets: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) -> Vec<(std::ops::Range<u32>, bool)> {
        let loaded = if test.bun.factories.is_empty() {
            Default::default()
        } else {
            graph.import_sources_with_projection(
                &[super::NodeId::file(file)],
                None,
                Some(graph.test_runtime_overlay()),
            )
        };
        let mut bodies = Vec::new();
        for factory in &test.bun.factories {
            let Some(name) = &factory.name else {
                self.gap = true;
                bodies.extend(factory.body.clone().map(|body| (body, false)));
                continue;
            };
            let paths = targets(std::slice::from_ref(name));
            if paths.iter().all(|path| !loaded.contains(path)) && !test.bun.uses.contains_key(name)
            {
                bodies.extend(factory.body.clone().map(|body| (body, false)));
            } else if let Some(body) = &factory.body {
                // A file root includes every nested callable. Registering an
                // object of functions never invokes its unused exports.
                let has_calls = graph.call_sites_in_file(file).iter().any(|site| {
                    site.invocation == InvocationKind::Call && body.contains(&site.offset)
                });
                let unused = factory.exports.is_some()
                    && !test.bun.uses.iter().any(|(specifier, uses)| {
                        !uses.is_empty()
                            && !paths.is_disjoint(&targets(std::slice::from_ref(specifier)))
                    });
                for path in paths {
                    let replacement = self.replacements.entry(path).or_default();
                    if !has_calls {
                        replacement
                            .exports
                            .extend(factory.exports.iter().flatten().cloned());
                    }
                }
                if unused || has_calls {
                    bodies.push((body.clone(), !unused));
                }
            } else {
                for path in paths {
                    self.replacements.entry(path).or_default();
                }
            }
        }
        bodies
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
            let matches = |active: HashSet<PathBuf>| !paths.is_disjoint(&active);
            if self.blocked.iter().any(|path| paths.contains(path)) {
                if paths.iter().any(|path| self.unclear_preload(path)) {
                    self.uncertain_sites.insert(site.offset);
                }
                self.sites.push(site.offset);
                continue;
            }
            let mut uncertain = false;
            let mut covered = true;
            for pos in super::preload::positions(test, specifier, &site.offset) {
                let active = |maybe| test.bun.covered(pos, maybe, targets);
                let certain = active(false);
                let possible = active(true);
                if let Some(node) = &site.target_node {
                    for (path, replacement) in &mut self.replacements {
                        replacement.record(
                            node,
                            possible.as_ref().is_none_or(|p| p.contains(path)),
                            certain.as_ref().is_some_and(|p| p.contains(path)),
                        );
                    }
                }
                uncertain |= !certain.is_some_and(matches);
                // An unread registration is a gap, not evidence that every
                // external call (including a direct enumerator) was replaced.
                covered &= possible.map_or(site.target_node.is_some(), matches);
            }
            if covered {
                uncertain |= !test.bun.factories.iter().any(|factory| {
                    factory
                        .name
                        .as_ref()
                        .is_some_and(|name| matches(targets(std::slice::from_ref(name))))
                        && factory
                            .exports
                            .as_ref()
                            .is_some_and(|exports| exports.contains(export_path))
                });
                if uncertain {
                    self.uncertain_sites.insert(site.offset);
                }
                self.sites.push(site.offset);
            }
        }
    }
}
