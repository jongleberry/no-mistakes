//! Direct single-enqueue calls inside open per-item loops and array callbacks.
pub(crate) use no_mistakes_core::codebase::rules::no_single_enqueue_in_loop::modules;
pub(crate) mod options;
mod scan;
mod targets;

use anyhow::{bail, Result};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub const RULE_ID: &str = "no-single-enqueue-in-loop";

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    options::validate(&rule.strict_rule_options()?).map(drop)
}

/// Whether configured single targets, or options that fail to parse, need the call graph.
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).iter().any(|application| {
        match application.try_rule_options::<options::Options>() {
            Ok(options) => options.has_single_targets(),
            Err(_) => true,
        }
    })
}

pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    demands_analysis(config).then(|| GraphBuildPlan {
        calls: true,
        // Dotted selectors need the imported receiver even if the method is inherited.
        imports: config.rule_applications(RULE_ID).iter().any(|application| {
            application
                .try_rule_options::<options::Options>()
                .is_ok_and(|options| {
                    options.has_single_targets()
                        && options
                            .single
                            .iter()
                            .chain(&options.bulk)
                            .any(|target| target.export.contains('.'))
                })
        }),
        call_module_lookup: config.rule_applications(RULE_ID).iter().any(|application| {
            application
                .try_rule_options::<options::Options>()
                .is_ok_and(|options| {
                    options.has_single_targets()
                        && (!options.single.is_empty() || !options.bulk.is_empty())
                })
        }),
        ..GraphBuildPlan::default()
    })
}

pub fn check_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    catalog: Option<modules::ModuleCatalog<'_>>,
) -> Result<Vec<RuleFinding>> {
    let mut prepared = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options = application.try_rule_options()?;
        let targets = options::validate(&options)?;
        if options.has_single_targets() {
            prepared.push((application, targets));
        }
    }
    if prepared.is_empty() {
        return Ok(Vec::new());
    }
    let Some(graph) = graph else {
        bail!("{RULE_ID} requires the canonical call graph");
    };
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let specifiers = prepared.iter().flat_map(|(_, targets)| {
        targets
            .single
            .iter()
            .chain(&targets.bulk)
            .map(|(module, _)| module.clone())
    });
    let resolved = modules::resolve_modules(&root, specifiers, facts, catalog)?;
    let mut findings = Vec::new();
    for (application, targets) in &prepared {
        findings.extend(scan::scan(
            &root,
            config,
            application,
            targets,
            graph,
            facts,
            &resolved,
        )?);
    }
    findings.sort();
    Ok(findings)
}

#[cfg(test)]
mod tests;
