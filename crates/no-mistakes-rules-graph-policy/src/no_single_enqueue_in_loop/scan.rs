use super::modules::ResolvedModules;
use super::options::Targets;
use super::targets::matching_target;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

type PositionKey = (PathBuf, u32, Option<CallableId>, bool);

pub(super) fn scan(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    targets: &Targets,
    graph: &DepGraph,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    resolved: &ResolvedModules,
) -> Result<Vec<RuleFinding>> {
    let selected = selected_files(root, config, application, facts)?;
    let positions = per_item_positions(facts);
    let mut findings = Vec::new();
    for site in graph.resolved_call_sites() {
        let file = no_mistakes_core::codebase::ts_resolver::normalize_path(&site.file);
        if !selected.contains(&file) {
            continue;
        }
        let Some((line, construct)) = positions.get(&(
            file.clone(),
            site.offset,
            site.caller_id,
            site.invocation == InvocationKind::Callback,
        )) else {
            continue;
        };
        if !reported_construct(construct) {
            continue;
        }
        let Some(target) = matching_target(graph, targets, site, resolved) else {
            continue;
        };
        findings.push(finding(
            root,
            application,
            &file,
            *line,
            construct,
            site,
            target,
        ));
    }
    Ok(findings)
}

fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<HashSet<PathBuf>> {
    let files = no_mistakes_core::codebase::rules::selected_rule_files(
        root,
        config,
        application,
        facts.graph_file_universe(),
    )?;
    Ok(files
        .into_iter()
        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(&path))
        .collect())
}

fn per_item_positions(
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> BTreeMap<PositionKey, (u32, String)> {
    let mut positions = BTreeMap::new();
    for file in facts.graph_file_universe() {
        let Some(ts) = facts.get_ts_facts(file) else {
            continue;
        };
        let file = no_mistakes_core::codebase::ts_resolver::normalize_path(file);
        for call in &ts.per_item_calls {
            positions.insert(
                (file.clone(), call.offset, call.caller_id, call.is_callback),
                (call.line, call.construct.clone()),
            );
        }
    }
    positions
}

fn reported_construct(construct: &str) -> bool {
    matches!(
        construct,
        "for"
            | "for-of"
            | "for-in"
            | "while"
            | "do"
            | "map callback"
            | "forEach callback"
            | "flatMap callback"
    )
}

fn finding(
    root: &Path,
    application: &RuleDef,
    file: &Path,
    line: u32,
    construct: &str,
    site: &ResolvedCallSite,
    target: String,
) -> RuleFinding {
    let body = format!(
        "single enqueue `{}` (`{target}`) inside {construct}; call the configured bulk API once with the collection",
        site.source_callee
    );
    let message = application.with_message(body);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file: relative_slash_path(root, file),
        line: line as usize,
        message,
        import: Some(site.source_callee.to_string()),
        target: Some(target),
    }
}
