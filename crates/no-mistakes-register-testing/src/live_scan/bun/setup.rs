use super::{mocks::Resolve, CheckFactMap, Cuts, DepGraph};
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::integration_tests::types::ConfigProject;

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
            let Some(setup) = facts.ts.get(path).and_then(|f| f.dynamic_imports.as_ref()) else {
                cuts.gap = true;
                continue;
            };
            let modules = cuts.modules(path, setup, graph, &|names| resolve(names, path));
            std::sync::Arc::make_mut(&mut cuts.setup).extend(modules);
            cuts.preloads.push(path.clone());
            let certain = resolve(&setup.bun.deferred(), path);
            let possible = resolve(&setup.bun.deferred_names(true), path);
            cuts.gap |= !setup.bun.unread.is_empty();
            cuts.conditional
                .extend(possible.difference(&certain).cloned());
            let mut targets = possible
                .iter()
                .cloned()
                .map(|path| (path, None))
                .collect::<std::collections::HashSet<_>>();
            for factory in &setup.bun.factories {
                let Some(name) = &factory.name else {
                    cuts.gap = true;
                    continue;
                };
                let sources: Vec<_> = graph
                    .call_sites_in_file(path)
                    .iter()
                    .filter(|site| {
                        site.invocation == InvocationKind::Call
                            && factory
                                .body
                                .as_ref()
                                .is_some_and(|range| range.contains(&site.offset))
                    })
                    .map(no_mistakes_core::codebase::rules::call_policy::site_source_node)
                    .collect();
                for target in resolve(std::slice::from_ref(name), path) {
                    if let Some(exports) = &factory.exports {
                        if possible.contains(&target) {
                            targets.extend(
                                exports
                                    .iter()
                                    .map(|name| (target.clone(), Some(name.clone()))),
                            );
                        }
                    } else {
                        cuts.opaque.insert(target.clone());
                    }
                    // Probe calls in replacement bodies for scans independently
                    // of whether the original export has been replaced.
                    if !sources.is_empty() {
                        cuts.bodies
                            .entry(target)
                            .or_default()
                            .extend_from_slice(&sources);
                    }
                }
            }
            let windows = super::preload::Window::for_targets(
                graph,
                &cuts.preloads,
                path,
                setup,
                &targets,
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
}
