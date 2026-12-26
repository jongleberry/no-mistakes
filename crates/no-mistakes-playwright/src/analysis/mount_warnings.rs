use super::context::{AppMount, TestAnalysisContext};
use super::pipeline_test_analysis::PreparedTestFile;
use super::types::{CoverageReport, CoverageRoute};
use crate::facts::paths::relative_string;
use crate::playwright_tests::TestOccurrenceScope;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Candidates(BTreeMap<String, BTreeSet<String>>);

/// An unknown app mount removes a prefix of complete segments. Keep only
/// pages that some such prefix could expose, including the empty mount.
pub fn candidates(context: &TestAnalysisContext<'_>, specs: &[PreparedTestFile]) -> Candidates {
    let mut found = Candidates::default();
    if context.route_index.next_mount != AppMount::Unresolved {
        return found;
    }
    for spec in specs {
        let bases = spec.test_file.base_urls();
        let file = relative_string(context.root, &spec.test_file.path);
        for raw in spec.occurrences.urls() {
            if !context.test_policy.allows(raw.status)
                || raw.scope == TestOccurrenceScope::TeardownHook
            {
                continue;
            }
            for url in crate::url::navigation_paths(&raw.value, &bases) {
                let path = url.split(['?', '#']).next().unwrap_or_default();
                for suffix in path
                    .match_indices('/')
                    .map(|(at, _)| &path[at..])
                    .chain(["/"])
                {
                    for route in context.route_index.matching(suffix) {
                        found
                            .0
                            .entry(route.route_file.to_string())
                            .or_default()
                            .insert(file.clone());
                    }
                }
            }
        }
    }
    found
}

impl Candidates {
    pub fn apply(mut self, report: &mut CoverageReport) {
        for route in &mut report.routes {
            if route.covered {
                continue;
            }
            if let Some(specs) = self.0.remove(&route.file) {
                route.unresolved_mount = true;
                route.possible_tests.extend(specs);
                route.possible_tests.sort();
                route.possible_tests.dedup();
                report.warnings.extend(route.uncertainty_message());
            }
        }
    }
}

impl CoverageRoute {
    pub(crate) fn uncertainty_message(&self) -> Option<String> {
        if self.unresolved_mount {
            return Some(format!(
                "Cannot determine coverage for route `{}` because the Next.js basePath is unreadable. Use a literal basePath or verify {}.",
                self.route, self.possible_tests.join(", ")
            ));
        }
        crate::routes::intercepted(&self.file)
            .then(|| crate::routes::interception_warning(&self.route))
    }
}
