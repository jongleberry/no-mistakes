use crate::codebase::ts_source::SourceStore;
use crate::config::source_locations::ConfigLocations;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
pub(super) struct Locations {
    by_file: BTreeMap<String, Option<ConfigLocations>>,
}

impl Locations {
    pub(super) fn locate(
        &mut self,
        root: &Path,
        sources: &SourceStore,
        findings: Vec<no_mistakes_rules_actions::workflow_topology_policy::LocatedFinding>,
    ) -> Vec<RuleFinding> {
        findings
            .into_iter()
            .map(|located| {
                let mut finding = located.finding;
                let file = &finding.file;
                let document = self.by_file.entry(file.to_owned()).or_insert_with(|| {
                    let path = crate::config::resolve(root, Path::new(file));
                    reread_source(sources, &path)
                        .and_then(|source| ConfigLocations::parse(&source, &path))
                });
                finding.line = document
                    .as_ref()
                    .and_then(|locations| {
                        locations.line(&located.path).or_else(|| {
                            located
                                .fallback_path
                                .as_ref()
                                .and_then(|fallback| locations.line(fallback))
                        })
                    })
                    .unwrap_or(1);
                finding
            })
            .collect()
    }
}
