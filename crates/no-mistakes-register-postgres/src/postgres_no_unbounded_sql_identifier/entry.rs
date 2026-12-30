use super::{application, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{Effort, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let normalized = normalize_path(root);
    let root = normalized.as_path();
    let mut findings = Vec::new();
    for (index, application) in config.rule_application_entries(RULE_ID) {
        let policy = config.effective_rule_analysis(application)?;
        if policy.effort == Effort::Low {
            findings.extend(crate::postgres_sql_cross_file::low::check(
                root,
                config,
                application,
                index,
                facts,
                RULE_ID,
            )?);
        } else {
            findings.extend(application::check(
                root,
                config,
                application,
                index,
                graph.expect("postgres-no-unbounded-sql-identifier requires canonical graph"),
                facts,
                sources,
            )?);
        }
    }
    crate::sort_findings(&mut findings);
    Ok(findings)
}
