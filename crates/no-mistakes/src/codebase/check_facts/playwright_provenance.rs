use super::{CheckFactPlan, CheckFileFacts, FactRequest};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

mod config_imports;
mod exports;
mod local;
mod project_lists;
mod projection;
mod resolver;
use exports::ExportLookup;

pub(super) fn project(
    session: FactRequest<'_>,
    root: &Path,
    sources: &SourceStore,
    plan: &CheckFactPlan,
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    let configs = config_imports::importers(plan, facts);
    let spec_files = || {
        let paths = plan.test_reliability_paths.iter();
        paths.filter_map(|(path, demand)| {
            (plan.playwright_fixture_support && demand.includes_playwright_tests()).then_some(path)
        })
    };
    let mut pending = spec_files()
        .filter_map(|path| Some((path, facts.get(path)?)))
        .flat_map(|(path, file)| {
            file.test_reliability.iter().flat_map(|location| {
                location
                    .playwright_import
                    .iter()
                    .map(|import| {
                        (
                            path.clone(),
                            import.clone(),
                            location.playwright_wrappers.clone(),
                        )
                    })
                    .chain(
                        location
                            .playwright_candidates
                            .iter()
                            .map(|import| (path.clone(), import.clone(), Vec::new())),
                    )
            })
        })
        .collect::<FxHashSet<_>>();
    let clients = local::collect(facts, &mut pending);
    if configs.is_empty() && pending.is_empty() {
        return;
    }
    resolver::with(session, root, sources, plan, |resolver, visible| {
        config_imports::resolve(resolver, &configs, facts);
        let mut support = FxHashMap::default();
        project_lists::resolve(
            project_lists::Context {
                session,
                root,
                sources,
                plan,
                resolver,
                visible,
            },
            &configs,
            facts,
            &mut support,
        );
        if pending.is_empty() {
            if plan.needs_sql_importers() {
                for (path, helper) in support {
                    facts.insert(path, helper);
                }
            }
            return;
        }
        let support_plan = CheckFactPlan {
            server_route_client_boundary: !clients.is_empty(),
            playwright_fixture_support: true,
            test_reliability_project_lists: plan.test_reliability_project_lists,
            postgres_importer_evidence: plan.needs_sql_importers(),
            ..CheckFactPlan::default()
        };
        let mut lookup = ExportLookup::new(resolver, visible);
        let mut wave = Vec::new();
        for (path, import, wrappers) in &pending {
            if !import.is_playwright_test() {
                if let Some(key) = lookup.local(path, import) {
                    wave.push(key);
                }
            }
            for wrapper in wrappers {
                if let Some(key) = lookup.local(path, &wrapper.callee) {
                    wave.push(key);
                }
            }
        }
        let mut attempted = PathSet::default();
        while !wave.is_empty() && crate::invocation::check_timeout().is_ok() {
            wave.sort();
            wave.dedup();
            let mut missing = wave
                .iter()
                .filter(|key| {
                    !support.contains_key(&key.file)
                        && facts
                            .get(&key.file)
                            .is_none_or(|file| !file.parsed && file.parse_error.is_none())
                        && attempted.insert(key.file.clone())
                })
                .map(|key| key.file.clone())
                .collect::<Vec<_>>();
            missing.sort();
            support.extend(super::collect_helpers::collect_fact_entries_with_sources(
                session,
                root,
                &missing,
                &support_plan,
                None,
                sources,
            ));
            let mut next = Vec::new();
            for key in wave {
                if lookup.contains(&key) {
                    continue;
                }
                let file = support.get(&key.file).or_else(|| facts.get(&key.file));
                lookup.add(&mut next, key, file);
            }
            wave = next;
        }
        let relationships = lookup.finalize();
        local::apply(facts, &support, &lookup, &relationships, &pending, clients);
        if plan.needs_sql_importers() {
            for (path, helper) in support {
                facts.insert(path, helper);
            }
        }
        projection::apply(root, facts, spec_files(), pending, &lookup, &relationships);
    });
}
