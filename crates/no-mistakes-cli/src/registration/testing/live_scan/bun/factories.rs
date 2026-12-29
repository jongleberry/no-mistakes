use super::{Cuts, DepGraph, NodeId, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::{BTreeSet, HashSet};

impl Cuts {
    pub(in super::super) fn factory_roots(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.bodies
            .values()
            .flatten()
            .filter(|_| self.probe)
            .cloned()
    }

    pub(super) fn factory_bodies(
        &mut self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        targets: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) -> Vec<(std::ops::Range<u32>, bool)> {
        let loaded = if test.bun.factories.is_empty() && self.bodies.is_empty() {
            Default::default()
        } else {
            graph.import_sources_with_projection(
                &[super::NodeId::file(file)],
                None,
                Some(graph.test_runtime_overlay()),
            )
        };

        let edges = graph.test_runtime_edges(Some(graph.test_runtime_overlay()));
        let kinds = super::super::reachable::load_kinds();
        // Static bindings in the registering file have use facts. For a
        // helper, a load of the target means we cannot rule out a use.
        let imported_by = |path: &Path, files: &BTreeSet<PathBuf>| {
            edges
                .reverse_neighbors(&NodeId::file(path))
                .into_iter()
                .flatten()
                .any(|(source, kind)| {
                    kinds.contains(kind)
                        && source
                            .as_file()
                            .is_some_and(|p| p != file && files.contains(p))
                })
        };
        let setup = &self.setup;
        self.bodies
            .retain(|path, _| loaded.contains(path) || imported_by(path, &setup.possible));
        let may_use =
            |paths: &HashSet<PathBuf>| {
                paths.iter().any(|path| imported_by(path, &loaded))
                    || test.bun.loads.iter().any(|(name, _, _)| {
                        !paths.is_disjoint(&targets(std::slice::from_ref(name)))
                    })
                    || test.bun.loader_calls.iter().any(|(specifier, uses)| {
                        uses.iter().any(|call| !call.positions.is_empty())
                            && !paths.is_disjoint(&targets(std::slice::from_ref(specifier)))
                    })
            };
        self.classify_factories(file, test, graph, targets, &loaded, &may_use)
    }

    fn classify_factories(
        &mut self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        targets: &dyn Fn(&[String]) -> HashSet<PathBuf>,
        loaded: &BTreeSet<PathBuf>,
        may_use: &dyn Fn(&HashSet<PathBuf>) -> bool,
    ) -> Vec<(std::ops::Range<u32>, bool)> {
        let mut bodies = Vec::new();
        for factory in &test.bun.factories {
            let Some(name) = &factory.name else {
                self.gap = true;
                bodies.extend(factory.body.clone().map(|body| (body, false)));
                continue;
            };
            let paths = targets(std::slice::from_ref(name));
            if paths.iter().all(|path| !loaded.contains(path))
                && !test.bun.loader_calls.contains_key(name)
            {
                bodies.extend(factory.body.clone().map(|body| (body, false)));
            } else if let Some(body) = &factory.body {
                // A file root includes every nested callable. Registering an
                // object of functions never invokes its unused exports.
                let has_calls = graph.call_sites_in_file(file).iter().any(|site| {
                    site.invocation == InvocationKind::Call && body.contains(&site.offset)
                });
                let unused = factory.exports.is_some() && !may_use(&paths);
                for path in paths {
                    for export in factory.exports.iter().flatten() {
                        self.replacements
                            .entry((path.clone(), Some(export.clone())))
                            .or_default();
                    }
                    if factory.exports.is_none() {
                        self.replacements.entry((path, None)).or_default();
                    }
                }
                if unused || has_calls {
                    bodies.push((body.clone(), !unused));
                }
            } else {
                for path in paths {
                    self.replacements.entry((path, None)).or_default();
                }
            }
        }
        bodies
    }
}
