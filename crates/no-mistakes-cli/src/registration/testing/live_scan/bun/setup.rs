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
            cuts.preloads.push(path.clone());
            let certain = resolve(&setup.bun.deferred(), path);
            let possible = resolve(&setup.bun.deferred_names(true), path);
            cuts.gap |= !setup.bun.unread.is_empty();
            cuts.conditional
                .extend(possible.difference(&certain).cloned());
            for factory in &setup.bun.factories {
                let Some(name) = &factory.name else {
                    cuts.gap = true;
                    continue;
                };
                if factory.exports.is_none()
                    || factory.body.as_ref().is_some_and(|range| {
                        graph.call_sites_in_file(path).iter().any(|site| {
                            site.invocation == InvocationKind::Call && range.contains(&site.offset)
                        })
                    })
                {
                    cuts.opaque
                        .extend(resolve(std::slice::from_ref(name), path));
                }
            }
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
}
