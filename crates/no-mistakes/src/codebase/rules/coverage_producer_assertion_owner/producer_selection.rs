use super::{config, Result, NodeId, Options, Path, DepGraph, TsFactLookup, AnalysisSession, RULE_ID};
use crate::codebase::rules::path_filter::RulePathFilter;
use std::path::PathBuf;

type Producer = (config::Function, Result<NodeId>);

pub(super) fn resolve(
    options: &Options,
    root: &Path,
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    filter: &RulePathFilter,
) -> Vec<Producer> {
    options
        .producers
        .iter()
        .map(|producer| (producer.clone(), producer.resolve(root, graph, facts)))
        .filter(|(_, node)| match node {
            Ok(node) => filter.is_match(node.as_file().expect("callable file")),
            Err(_) => true,
        })
        .collect()
}

pub(super) fn declaration_files(producers: &[Producer]) -> Vec<PathBuf> {
    producers
        .iter()
        .filter_map(|(_, node)| node.as_ref().ok())
        .map(|node| node.as_file().expect("callable file").to_owned())
        .collect()
}

pub(super) fn record_gaps(session: Option<&AnalysisSession>, files: &[PathBuf]) {
    if let Some(session) = session.filter(|session| session.partial_checks_enabled()) {
        for file in files {
            session.record_check_file_analysis_gap(RULE_ID, file);
        }
    }
}
