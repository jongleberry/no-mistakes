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
}

type Resolve<'a> = dyn Fn(&[String], &Path) -> HashSet<PathBuf> + 'a;

impl Cuts {
    pub(super) fn prepare(
        file: &Path,
        test: &TestFacts,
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
            cuts.blocked.extend(possible);
        }
        cuts.blocked.sort();
        cuts.blocked.dedup();
        if test.bun.factories.is_empty() && cuts.blocked.is_empty() {
            return cuts;
        }
        let targets = |names: &[String]| resolve(names, file);
        let loaded = graph.import_sources_with_projection(
            &[super::NodeId::file(file)],
            None,
            Some(graph.test_runtime_overlay()),
        );
        let mut inert = Vec::new();
        for factory in &test.bun.factories {
            let Some(name) = &factory.name else {
                cuts.gap = true;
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
                if unused {
                    inert.push(body.clone());
                } else {
                    cuts.gap |= has_calls || factory.exports.is_none();
                }
            } else {
                cuts.gap = true;
            }
        }
        for site in graph.call_sites_in_file(file) {
            if inert.iter().any(|body| body.contains(&site.offset)) {
                cuts.sites.push(site.offset);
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
            if cuts.blocked.iter().any(|path| paths.contains(path)) {
                cuts.sites.push(site.offset);
                continue;
            }
            // Imported references in immediate helpers carry their actual call
            // positions, which may straddle the registration.
            let mut positions = test
                .bun
                .uses
                .get(specifier)
                .into_iter()
                .flatten()
                .filter(|pos| pos.last() == Some(&site.offset))
                .map(Vec::as_slice)
                .peekable();
            let fallback = positions
                .peek()
                .is_none()
                .then_some(std::slice::from_ref(&site.offset));
            let mut uncertain = false;
            let covered = positions.chain(fallback).all(|pos| {
                let active = |maybe| test.bun.covered(pos, maybe, targets);
                uncertain |= !active(false).is_some_and(matches);
                active(true).is_none_or(matches)
            });
            cuts.gap |= covered && uncertain;
            if covered {
                cuts.gap |= !test.bun.factories.iter().any(|factory| {
                    factory
                        .name
                        .as_ref()
                        .is_some_and(|name| matches(targets(std::slice::from_ref(name))))
                        && factory
                            .exports
                            .as_ref()
                            .is_some_and(|exports| exports.contains(export_path))
                });
                cuts.sites.push(site.offset);
            }
        }
        cuts
    }
}
