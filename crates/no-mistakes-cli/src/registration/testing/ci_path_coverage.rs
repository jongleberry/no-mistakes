use no_mistakes_core::codebase::rules::rule_set::{
    CiPathCoverageOutcome, VitestCiPathCoverageRule,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rules_testing::vitest_ci_path_coverage::{
    ci_filters_from_parsed_with_sources, evaluate_units,
};
use std::path::Path;
use std::sync::Arc;

struct StoreSources<'a>(&'a SourceStore);

impl RuleSources for StoreSources<'_> {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.0.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.0.read_source_path(path)
    }
}

pub(super) const RULE: VitestCiPathCoverageRule = VitestCiPathCoverageRule {
    evaluate: |request| {
        let sources = StoreSources(request.sources);
        let (filters, mut findings) = ci_filters_from_parsed_with_sources(
            request.root,
            &request.opts.workflows,
            request.workflows,
            &sources,
        );
        let (unfiltered_file, unfiltered_line) = if filters.is_empty() {
            (request.unfiltered)()
        } else {
            (String::new(), 1)
        };
        let unit_diag = evaluate_units(
            request.root,
            request.opts,
            request.files,
            request.all_files,
            &filters,
            (&unfiltered_file, unfiltered_line),
            request.units,
        )?;
        findings.extend(unit_diag.findings);
        Ok(CiPathCoverageOutcome {
            findings,
            unanalyzable: unit_diag.unanalyzable,
        })
    },
};
