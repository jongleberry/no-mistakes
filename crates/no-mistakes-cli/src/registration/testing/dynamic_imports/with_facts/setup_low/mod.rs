pub(crate) mod classify;

use super::super::setup_helper_graph;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::{Effort, NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) const REWRITE: &str = "use a top-level static import, a vi.mock or jest.mock call, or a literal require() in the setup file";

pub(super) struct Outcome {
    pub(super) reached: Vec<PathBuf>,
    pub(super) mocks: HashSet<PathBuf>,
    pub(super) diagnostics: AnalysisDiagnostics,
}

pub(in super::super) struct Policy {
    pub(super) low: bool,
    pub(in super::super) unanalyzable: Unanalyzable,
}

/// The rule checks each test once. Any application that is not low keeps that
/// shared walk at max, so a max application cannot lose findings.
pub(in super::super) fn policy(config: &NoMistakesConfig) -> Result<Policy> {
    let mut saw = false;
    let mut low = true;
    let mut unanalyzable = Unanalyzable::Ignore;
    for rule in config.rule_applications(super::super::RULE_ID) {
        saw = true;
        let resolved = config.effective_rule_analysis(rule)?;
        if resolved.effort != Effort::Low {
            low = false;
        }
        unanalyzable = unanalyzable.stricter(resolved.unanalyzable);
    }
    if !saw {
        return Ok(Policy {
            low: false,
            unanalyzable: Unanalyzable::Report,
        });
    }
    Ok(Policy { low, unanalyzable })
}

pub(super) struct Group<'a> {
    pub(super) runtime: &'a no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
    pub(super) audit: &'a super::receivers::ReceiverAudit,
    pub(super) files: &'a [PathBuf],
    pub(super) root: &'a Path,
    pub(super) resolver: &'a no_mistakes_core::codebase::ts_resolver::ScopedImportResolver<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: &'a GraphFiles,
    pub(super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(super) shared: &'a CheckFactMap,
    pub(super) unanalyzable: Unanalyzable,
}

pub(super) fn from_group(group: Group<'_>) -> Result<Outcome> {
    let cache = RefCell::new(HashMap::new());
    let mut mocks = HashSet::new();
    let mut reached = Vec::new();
    for setup in group.files {
        let classified = remember(&cache, setup, || load_setup(&group, setup))?;
        mocks.extend(resolved(&classified.accepted_mocks, setup, &group));
        reached.push(setup.clone());
        let mut active = Vec::new();
        mocks.extend(setup_helper_graph::collect(
            (group.graph, Some(group.runtime)),
            setup,
            group.visible_files,
            &mocks,
            |file| {
                let classified = remember(&cache, file, || load_helper(&group, file))?;
                Ok(resolved(&classified.accepted_mocks, file, &group))
            },
            |file| match remember(&cache, file, || load_helper(&group, file)) {
                Ok(classified) => resolved(&classified.accepted_requires, file, &group),
                Err(_) => HashSet::new(),
            },
            |file| active.push(file.to_path_buf()),
        )?);
        reached.extend(active);
    }
    reached.sort();
    reached.dedup();
    let mut diagnostics = AnalysisDiagnostics::default();
    for file in &reached {
        group.audit.record(group.shared, file);
        let classified = ready(&cache, file)?;
        for shape in classified.rejected {
            diagnostics.unanalyzable(group.unanalyzable, finding(group.root, file, &shape));
        }
    }
    Ok(Outcome {
        reached,
        mocks,
        diagnostics,
    })
}

fn finding(root: &Path, file: &Path, shape: &classify::Rejected) -> RuleFinding {
    let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, file);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel.clone(),
        line: shape.line,
        message: format!(
            "{rel}:{}: setup reachability is unanalyzable at effort low; {REWRITE}",
            shape.line
        ),
        import: None,
        target: Some(shape.target.to_string()),
    }
}

fn resolved(specifiers: &[String], file: &Path, group: &Group<'_>) -> HashSet<PathBuf> {
    super::super::runtime::resolve_loads(
        specifiers,
        file,
        group.resolver,
        group.graph_files,
        group.runtime,
    )
}

include!("prepared_classification.rs");

#[cfg(test)]
mod tests;
