use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::source_locations::ConfigLocations;
use no_mistakes_rule_kernel::config_entries::{ConfigEntries, Entry};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
pub(crate) struct Locations {
    by_file: BTreeMap<String, Option<ConfigLocations>>,
}

impl Locations {
    pub(crate) fn locate(
        &mut self,
        root: &Path,
        sources: &SourceStore,
        entries: &ConfigEntries,
        findings: Vec<no_mistakes_rules_actions::workflow_topology_policy::LocatedFinding>,
    ) -> Vec<RuleFinding> {
        findings
            .into_iter()
            .map(|located| {
                let mut finding = located.finding;
                if let Some((option, key)) = located.config_entry {
                    (finding.file, finding.line) = entries.location(option, Entry::Key(&key));
                    return finding;
                }
                let file = &finding.file;
                let document = self.by_file.entry(file.to_owned()).or_insert_with(|| {
                    let path = no_mistakes_core::config::resolve(root, Path::new(file));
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
