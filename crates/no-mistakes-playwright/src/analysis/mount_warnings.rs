use super::context::{AppMount, TestAnalysisContext};
use super::pipeline_test_analysis::PreparedTestFile;
use super::types::{CoverageReport, CoverageRoute};
use crate::facts::paths::relative_string;
use crate::playwright_tests::TestOccurrenceScope;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Candidates {
    specs: BTreeMap<String, BTreeSet<String>>,
    config: Option<(String, u32)>,
}

pub(crate) const MESSAGE: &str = "Cannot determine Playwright coverage because the Next.js basePath is unreadable. Set a literal basePath or verify the affected navigations.";

pub fn candidates(context: &TestAnalysisContext<'_>, specs: &[PreparedTestFile]) -> Candidates {
    let mut found = Candidates::default();
    let AppMount::Unresolved { file, line } = &context.route_index.next_mount else {
        return found;
    };
    found.config = Some((file.clone(), *line));
    for spec in specs {
        let bases = spec.test_file.base_urls();
        let file = relative_string(context.root, &spec.test_file.path);
        for raw in spec.occurrences.urls() {
            if !context.test_policy.allows(raw.status)
                || raw.scope == TestOccurrenceScope::TeardownHook
            {
                continue;
            }
            for page in context.route_index.visits(&raw.value, &bases).uncertain {
                found.specs.entry(page).or_default().insert(file.clone());
            }
        }
    }
    found
}

impl Candidates {
    pub fn apply(mut self, report: &mut CoverageReport) {
        let Some(config) = self.config else { return };
        let mut reported = false;
        for route in &mut report.routes {
            if route.covered {
                continue;
            }
            if let Some(specs) = self.specs.remove(&route.file) {
                route.unresolved_mount = Some(config.clone());
                route.possible_tests.extend(specs);
                route.possible_tests.sort();
                route.possible_tests.dedup();
                if !reported {
                    report
                        .warnings
                        .push(format!("{}:{}: {MESSAGE}", config.0, config.1));
                    reported = true;
                }
            }
        }
    }
}

impl CoverageRoute {
    pub(crate) fn uncertainty_message(&self) -> Option<String> {
        crate::routes::intercepted(&self.file)
            .then(|| crate::routes::interception_warning(&self.route))
    }
}
