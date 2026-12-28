use super::{CheckFactMap, DepGraph, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallTarget;
use no_mistakes_core::integration_tests::types::ConfigProject;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::HashSet;

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) struct Cuts {
    pub preloads: Vec<PathBuf>,
    pub blocked: Vec<PathBuf>,
    pub sites: Vec<u32>,
    pub gap: bool,
    pub(super) windows: std::sync::Arc<super::BTreeMap<PathBuf, super::preload::Window>>,
    pub(super) replacements: super::helpers::Replacements,
}

type Resolve<'a> = dyn Fn(&[String], &Path) -> HashSet<PathBuf> + 'a;

impl Cuts {
    pub(super) fn prepare(
        project: &ConfigProject,
        graph: &DepGraph,
        facts: &CheckFactMap,
        resolve: &Resolve<'_>,
    ) -> Self {
        let mut cuts = Self::default();
        for preload in &project.vitest_setup {
            let Some(path) = &preload.resolved_path else {
                cuts.gap = true;
                continue;
            };
            cuts.preloads.push(path.clone());
            let Some(setup) = facts.ts.get(path).and_then(|f| f.dynamic_imports.as_ref()) else {
                cuts.gap = true;
                continue;
            };
            let certain = resolve(&setup.bun.deferred(), path);
            let possible = resolve(&setup.bun.deferred_names(true), path);
            cuts.gap |= certain != possible || !setup.bun.unread.is_empty();
            cuts.gap |= setup.bun.factories.iter().any(|factory| {
                factory.exports.is_none()
                    || factory.body.as_ref().is_some_and(|range| {
                        graph.call_sites_in_file(path).iter().any(|site| {
                            site.invocation == InvocationKind::Call && range.contains(&site.offset)
                        })
                    })
            });
            let windows = super::preload::Window::for_targets(
                graph,
                &cuts.preloads,
                path,
                setup,
                &possible,
                &|names| resolve(names, path),
            );
            for (target, window) in windows {
                std::sync::Arc::make_mut(&mut cuts.windows)
                    .entry(target)
                    .or_insert(window);
            }
            cuts.blocked.extend(possible);
        }
        cuts.blocked.sort();
        cuts.blocked.dedup();
        cuts
    }

    pub(super) fn for_test(
        &self,
        file: &Path,
        test: &TestFacts,
        graph: &DepGraph,
        resolve: &Resolve<'_>,
    ) -> Self {
        let mut cuts = self.clone();
        if test.bun.factories.is_empty() && cuts.blocked.is_empty() {
            return cuts;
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
        let loaded = if test.bun.factories.is_empty() {
            Default::default()
        } else {
            graph.import_sources_with_projection(
                &[super::NodeId::file(file)],
                None,
                Some(graph.test_runtime_overlay()),
            )
        };
        let mut inert = Vec::new();
        for factory in &test.bun.factories {
            let Some(name) = &factory.name else {
                self.gap = true;
                continue;
            };
            let paths = targets(std::slice::from_ref(name));
            if paths.iter().all(|path| !loaded.contains(path)) && !test.bun.uses.contains_key(name)
            {
                inert.extend(factory.body.clone());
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
                if unused {
                    inert.push(body.clone());
                } else {
                    self.gap |= has_calls || factory.exports.is_none();
                }
            } else {
                self.gap = true;
            }
        }
        for site in graph.call_sites_in_file(file) {
            if inert.iter().any(|body| body.contains(&site.offset)) {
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
                covered &= possible.is_none_or(matches);
            }
            self.gap |= covered && uncertain;
            if covered {
                self.gap |= !test.bun.factories.iter().any(|factory| {
                    factory
                        .name
                        .as_ref()
                        .is_some_and(|name| matches(targets(std::slice::from_ref(name))))
                        && factory
                            .exports
                            .as_ref()
                            .is_some_and(|exports| exports.contains(export_path))
                });
                self.sites.push(site.offset);
            }
        }
    }
}
