use super::RULE_ID;
use crate::codebase::dependencies::graph::{CallRoot, DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_rules_quality::entrypoint_effect_barrier::Options;
use std::path::{Path, PathBuf};

pub(crate) struct Selection {
    pub entrypoint_files: Vec<PathBuf>,
    pub barrier_nodes: Vec<NodeId>,
    pub excluded: Vec<NodeId>,
    pub findings: Vec<RuleFinding>,
    invalid: bool,
}

impl Selection {
    pub fn configured(&self) -> bool {
        !self.invalid && !self.entrypoint_files.is_empty() && !self.excluded.is_empty()
    }
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        effect_selectors: config
            .effects
            .values()
            .any(|effect| !effect.targets.is_empty()),
        ..Default::default()
    })
}

pub(crate) fn validate(
    options: &Options,
    config: &NoMistakesConfig,
) -> Result<()> {
    if options.entrypoints.is_empty() {
        bail!("{RULE_ID}: options.entrypoints must select at least one handler file");
    }
    if options.effects.is_empty() {
        bail!("{RULE_ID}: options.effects must select at least one configured effect kind");
    }
    if options.barriers.is_empty() {
        bail!("{RULE_ID}: options.barriers must name at least one barrier function");
    }
    if options
        .entrypoints
        .iter()
        .any(|pattern| pattern.trim().is_empty())
    {
        bail!("{RULE_ID}: entrypoints require non-empty glob patterns");
    }
    if options.barriers.iter().any(|barrier| {
        barrier.module.trim().is_empty() || barrier.export.trim().is_empty()
    }) {
        bail!("{RULE_ID}: barriers require non-empty module and export");
    }
    if options
        .allow
        .iter()
        .any(|allow| allow.file.is_empty() || allow.line == Some(0))
    {
        bail!("{RULE_ID}: allow entries require a non-empty file and positive line when supplied");
    }
    for kind in &options.effects {
        let Some(effect) = config.effects.get(kind) else {
            bail!("{RULE_ID}: unknown effects kind `{kind}`");
        };
        crate::effect_provenance::validate(effect, kind)?;
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "selection needs the filter, graph file universe, and target roots as independent prepared inputs"
)]
pub(super) fn select(
    root: &Path,
    config: &NoMistakesConfig,
    application: &crate::config::v2::schema::RuleDef,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    graph: &DepGraph,
    filter: &RulePathFilter,
    graph_files: &[PathBuf],
    target_roots: &[PathBuf],
) -> Selection {
    let options: Options = application
        .try_rule_options()
        .expect("rule options already decoded");
    let anchor = ConfigAnchor::resolve(root, config, sources, application);
    let mut findings = Vec::new();
    let mut entrypoint_files = Vec::new();
    for (index, pattern) in options.entrypoints.iter().enumerate() {
        match crate::codebase::rules::matching_files(
            root,
            std::slice::from_ref(pattern),
            graph_files,
            target_roots,
        ) {
            Ok(matches) if matches.is_empty() => {
                invalid(&mut findings, &anchor, "entrypoints", index, pattern, "matched no files");
            }
            Ok(matches) => entrypoint_files.extend(
                matches.into_iter().filter(|file| filter.is_match(file)),
            ),
            Err(error) => invalid(
                &mut findings,
                &anchor,
                "entrypoints",
                index,
                pattern,
                &format!("is invalid: {error}"),
            ),
        }
    }
    entrypoint_files.sort();
    entrypoint_files.dedup();
    let mut barrier_nodes = Vec::new();
    let mut excluded = Vec::new();
    let mut invalid = false;
    for (index, barrier) in options.barriers.iter().enumerate() {
        let nodes = graph.module_export_nodes(&barrier.module, &barrier.export);
        if nodes.is_empty() {
            invalid = true;
            findings.push(config_finding(
                &anchor,
                anchor.option_item_line("barriers", index),
                &format!(
                    "barrier `{}` export `{}` resolves to no repository callable",
                    barrier.module, barrier.export
                ),
                Some(format!("{}#{}", barrier.module, barrier.export)),
            ));
            continue;
        }
        let files = nodes
            .iter()
            .filter_map(|node| node.as_file().map(Path::to_path_buf))
            .collect::<Vec<_>>();
        barrier_nodes.extend(nodes.iter().cloned());
        excluded.extend(nodes);
        for file in files {
            excluded.extend(graph.expand_call_roots(&[CallRoot::File(file)]));
        }
    }
    barrier_nodes.sort();
    barrier_nodes.dedup();
    excluded.sort();
    excluded.dedup();
    if entrypoint_files.is_empty() {
        invalid = true;
    }
    Selection {
        entrypoint_files,
        barrier_nodes,
        excluded,
        findings,
        invalid,
    }
}

fn invalid(
    findings: &mut Vec<RuleFinding>,
    anchor: &ConfigAnchor,
    option: &str,
    index: usize,
    value: &str,
    detail: &str,
) {
    findings.push(config_finding(
        anchor,
        anchor.option_item_line(option, index),
        &format!("{option} pattern `{value}` {detail}"),
        Some(value.to_string()),
    ));
}

fn config_finding(
    anchor: &ConfigAnchor,
    line: usize,
    message: &str,
    target: Option<String>,
) -> RuleFinding {
    anchor.emit(RULE_ID, line, format!("{RULE_ID}: {message}"), None, target)
}
