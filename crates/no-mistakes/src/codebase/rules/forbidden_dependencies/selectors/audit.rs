use super::Selectors;
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::codebase::rules::allow_audit::{stale_finding, CheckedScope};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::rules::forbidden_dependencies::Options;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, DisableDirectivePolicy, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

impl Selectors<'_> {
    pub(crate) fn audit(
        &self,
        context: (&ConfigAnchor, &NoMistakesConfig, &RuleDef),
        opts: &Options,
        graph: &DepGraph,
        sources: Option<&SourceStore>,
        universe: Option<&crate::fx::PathSet>,
        scope: (
            &[PathBuf],
            Option<&crate::codebase::rules::allow_audit::MissingFiles>,
            bool,
        ),
    ) -> Vec<RuleFinding> {
        let (anchor, config, rule) = context;
        let policy = config.effective_unused_allow_policy(rule);
        if policy == DisableDirectivePolicy::Ignore {
            return Vec::new();
        }
        let (checked, missing, has_dotnet_errors) = scope;
        let Some(sources) = sources else {
            return Vec::new();
        };
        if graph.parse_errors().next().is_some()
            || !graph.resource_diagnostics().is_empty()
            || has_dotnet_errors
        {
            return Vec::new();
        }
        let target_files = graph
            .all_files()
            .filter_map(NodeId::as_file)
            .filter(|path| universe.is_none_or(|files| files.contains(*path)))
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        let targets = CheckedScope::new(self.root, Some(sources), &target_files);
        let source_scope = CheckedScope::new(self.root, Some(sources), checked);
        let mut findings = Vec::new();
        let inventory = sources.inventory().paths();
        for (index, exception) in self.exceptions.iter().enumerate() {
            let source_files = inventory
                .iter()
                .filter(|path| {
                    exception
                        .roots
                        .iter()
                        .any(|selector| selector.matches(self.root, path))
                })
                .collect::<Vec<_>>();
            let complete = !source_files.is_empty()
                && source_files.iter().all(|path| {
                    source_scope.exact(&crate::codebase::ts_source::relative_slash_path(
                        self.root, path,
                    ))
                });
            for item in exception.usage.unused() {
                let pattern = &opts.exceptions[index].allowed_files[item];
                if !(complete && targets.glob(pattern))
                    && !missing.is_some_and(|scope| scope.contains(pattern))
                {
                    continue;
                }
                findings.push(stale_finding(
                    anchor,
                    (&config.unused_allow_policies, policy),
                    super::super::RULE_ID,
                    &format!("exceptions[{index}].allowedFiles"),
                    pattern.clone(),
                    anchor.nested_option_item_line("exceptions", index, "allowedFiles", item),
                ));
            }
        }
        findings
    }
}
