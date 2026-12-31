use super::extract::extract_for_test;
use super::QueueIdent;
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::Hash;
use std::path::PathBuf;

/// Per-domain "do we need to compute this reverse index?" flags. Set only
/// the domains whose corresponding `removed_*` map was non-empty so the
/// per-test pass skips unused extraction work.
#[derive(Clone, Copy, Default)]
pub(in crate::configured_plan) struct DependentDomains {
    pub routes: bool,
    pub queues: bool,
    pub http: bool,
}

/// Playwright configuration needed to make the route reverse index
/// agree with what the normal `analyze_test_occurrences` would index:
/// the `navigation_helpers` allow `navigateTo(page, "/x")` and other
/// configured wrappers to register as URL occurrences. `base_urls`
/// carries the project's playwright `baseURL` settings so absolute
/// test URLs (`page.goto('https://app.example.com/dashboard')`) can be
/// stripped to the rooted form (`/dashboard`) the diff-side scanner
/// records.
#[derive(Default)]
pub(in crate::configured_plan) struct RouteDependentConfig {
    pub navigation_helpers: Vec<String>,
    pub base_urls: Vec<String>,
}

#[derive(Default)]
pub(super) struct PerTestExtraction {
    pub routes: Vec<String>,
    pub queues: Vec<QueueIdent>,
    pub http: Vec<String>,
}

#[derive(Default)]
pub(in crate::configured_plan) struct StringDomainDependents {
    pub routes: HashMap<String, Vec<PathBuf>>,
    pub queues: HashMap<QueueIdent, Vec<PathBuf>>,
    pub http: HashMap<String, Vec<PathBuf>>,
}

/// Run a single parallel pass over `all_tests`, parsing each file at most
/// once and extracting facts for every domain whose flag is set in
/// `domains`. Returns the merged reverse indexes. Domains with their flag
/// off come back empty.
pub(in crate::configured_plan) fn build_dependents(
    all_tests: &[PathBuf],
    domains: DependentDomains,
    route_config: &RouteDependentConfig,
) -> StringDomainDependents {
    if !domains.routes && !domains.queues && !domains.http {
        return StringDomainDependents::default();
    }
    let per_test: Vec<(PathBuf, PerTestExtraction)> = all_tests
        .par_iter()
        .map(|path| (path.clone(), extract_for_test(path, &domains, route_config)))
        .collect();
    let mut routes: Vec<(PathBuf, Vec<String>)> = Vec::with_capacity(per_test.len());
    let mut queues: Vec<(PathBuf, Vec<QueueIdent>)> = Vec::with_capacity(per_test.len());
    let mut http: Vec<(PathBuf, Vec<String>)> = Vec::with_capacity(per_test.len());
    for (path, ext) in per_test {
        if domains.routes {
            routes.push((path.clone(), ext.routes));
        }
        if domains.queues {
            queues.push((path.clone(), ext.queues));
        }
        if domains.http {
            http.push((path, ext.http));
        }
    }
    StringDomainDependents {
        routes: merge_dependents(routes),
        queues: merge_dependents(queues),
        http: merge_dependents(http),
    }
}

fn merge_dependents<K: Eq + Hash>(per_test: Vec<(PathBuf, Vec<K>)>) -> HashMap<K, Vec<PathBuf>> {
    let mut out: HashMap<K, Vec<PathBuf>> = HashMap::new();
    for (test, values) in per_test {
        for value in values {
            out.entry(value).or_default().push(test.clone());
        }
    }
    for tests in out.values_mut() {
        tests.sort();
        tests.dedup();
    }
    out
}
