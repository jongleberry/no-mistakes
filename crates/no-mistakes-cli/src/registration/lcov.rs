use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::lcov_providers::{self, LcovProvider, LcovProviders};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) struct Reports<'a> {
    root: &'a Path,
    facts: Option<&'a CheckFactMap>,
    providers: BTreeMap<&'a str, LcovProvider>,
}

impl<'a> Reports<'a> {
    pub(crate) fn new(
        root: &'a Path,
        facts: Option<&'a CheckFactMap>,
        rule: &str,
        providers: &LcovProviders,
        names: impl Iterator<Item = &'a str> + Clone,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            root,
            facts,
            providers: lcov_providers::resolve(rule, providers, names)?,
        })
    }

    // Filter before union so other shards keep their own evidence.
    pub(crate) fn reconcile(&self, name: &str, file: &str, lines: &mut BTreeMap<u32, u64>) {
        if self.providers.get(name) != Some(&LcovProvider::Bun) {
            return;
        }
        let path = RepoPath::resolve_os_path(self.root, file);
        let Some(structural) = self
            .facts
            .and_then(|facts| facts.ts.get(&path))
            .filter(|facts| facts.parse_error.is_none())
            .and_then(|facts| facts.complexity.structural_lines.as_ref())
        else {
            return;
        };
        lines.retain(|line, hits| *hits > 0 || !structural.contains(line));
    }
}
