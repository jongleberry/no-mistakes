//! Enforces the deliberately small documentation discovery graph used by agents.
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::StringOrList;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod baseline;
mod finding;
mod graph;
mod scope_state;
mod state;

use crate::markdown_baseline::Baseline;
use baseline::BaselineEntry;
use finding::finding;
use scope_state::{scoped_states, ScopeOptions};
use state::{expected_state, RuleState};

pub const RULE_ID: &str = "markdown-reachability";
const DEFAULT_ROOT_FILENAMES: &[&str] = &["CLAUDE.md"];
const DEFAULT_INDEX_FILENAMES: &[&str] = &["README.md"];
const DEFAULT_MAX_DEPTH: usize = 2;
type RuleStates = BTreeMap<String, RuleState>;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    root_filenames: Option<Vec<String>>,
    index_filenames: Option<Vec<String>>,
    exclude_roots: Option<StringOrList>,
    max_depth: Option<usize>,
    baseline_file: Option<PathBuf>,
}

pub struct CompiledOptions {
    roots: BTreeSet<String>,
    indexes: BTreeSet<String>,
    exclude_roots: GlobMatcher,
    max_depth: usize,
    baseline_file: Option<PathBuf>,
}

pub fn compile(options: &Options) -> Result<CompiledOptions> {
    let roots = filenames(&options.root_filenames, DEFAULT_ROOT_FILENAMES);
    let indexes = filenames(&options.index_filenames, DEFAULT_INDEX_FILENAMES);
    let exclude_roots = exclude_roots(&options.exclude_roots)?;
    let max_depth = validate_max_depth(options.max_depth)?;
    Ok(CompiledOptions {
        roots,
        indexes,
        exclude_roots,
        max_depth,
        baseline_file: options.baseline_file.clone(),
    })
}

pub struct Scope<'a> {
    pub targets: &'a [PathBuf],
    pub roots: &'a [PathBuf],
    pub markdown: &'a [PathBuf],
    pub all_files: &'a [PathBuf],
    pub disabled: &'a dyn Fn(&str) -> bool,
}

pub fn evaluate(
    root: &Path,
    policy: &CompiledOptions,
    scope: Scope<'_>,
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    let scope_options = ScopeOptions {
        roots: &policy.roots,
        indexes: &policy.indexes,
        exclude_roots: &policy.exclude_roots,
        max_depth: policy.max_depth,
        facts,
    };
    let (states, target_names) = scoped_states(
        root,
        scope.roots,
        scope.markdown,
        scope.targets,
        scope_options,
    )?;
    let baseline = Baseline::read(
        RULE_ID,
        root,
        policy.baseline_file.as_deref(),
        scope.all_files,
        scope.disabled,
    )?;
    collect_findings(
        &mut findings,
        root,
        states,
        &target_names,
        &baseline,
        scope.roots,
        policy.max_depth,
    )?;
    Ok(findings)
}

fn collect_findings(
    findings: &mut Vec<RuleFinding>,
    root: &Path,
    states: RuleStates,
    target_names: &BTreeSet<String>,
    baseline: &Baseline<'_, BaselineEntry>,
    scope_roots: &[PathBuf],
    max_depth: usize,
) -> Result<()> {
    for (baseline_key, state) in states {
        let expected = expected_state(state.depth, state.allowed);
        match (expected, baseline.rows.get(&baseline_key)) {
            (None, Some(_)) => findings.push(baseline.stale(
                &baseline_key,
                &state.finding_file,
                "the file is reachable; remove the entry",
            )),
            (None, None) => {}
            (Some(expected), Some(actual)) if actual == &expected => {}
            (Some(expected), Some(_)) => findings.push(baseline.stale(
                &baseline_key,
                &state.finding_file,
                &format!(
                    "the entry does not match the current state, {}; link the file from an index and remove the entry, or correct it",
                    expected.describe()
                ),
            )),
            (Some(expected), None) => findings.push(finding(
                &state.finding_file,
                &expected,
                max_depth,
                state.invalid_intermediary,
            )),
        }
    }
    for file in baseline.rows.keys() {
        if !target_names.contains(file) {
            let finding_file =
                super::markdown_scope::baseline_finding_key(root, scope_roots, file, RULE_ID)?;
            findings.push(baseline.stale(
                file,
                &finding_file,
                "the file is deleted or excluded; remove the entry",
            ));
        }
    }
    Ok(())
}

fn exclude_roots(configured: &Option<StringOrList>) -> Result<GlobMatcher> {
    let Some(configured) = configured else {
        return GlobMatcher::new(&[], &format!("{RULE_ID} excludeRoots"));
    };
    let patterns = configured.values();
    if patterns.is_empty() || patterns.iter().any(|pattern| pattern.trim().is_empty()) {
        anyhow::bail!("{RULE_ID}: excludeRoots must contain non-empty glob patterns");
    }
    GlobMatcher::new(&patterns, &format!("{RULE_ID} excludeRoots"))
}

fn validate_max_depth(configured: Option<usize>) -> Result<usize> {
    let depth = configured.unwrap_or(DEFAULT_MAX_DEPTH);
    if !(1..=3).contains(&depth) {
        anyhow::bail!("{RULE_ID} options.maxDepth must be 1, 2, or 3; index-only discovery supports no deeper graph")
    }
    Ok(depth)
}

fn filenames(configured: &Option<Vec<String>>, defaults: &[&str]) -> BTreeSet<String> {
    configured
        .as_ref()
        .map(|items| items.iter().cloned().collect())
        .unwrap_or_else(|| defaults.iter().map(|item| (*item).to_string()).collect())
}

fn is_named(path: &Path, names: &BTreeSet<String>) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| names.contains(name))
}

pub fn validate_options(options: &Options) -> Result<()> {
    exclude_roots(&options.exclude_roots)?;
    validate_max_depth(options.max_depth)?;
    Ok(())
}
#[cfg(test)]
mod tests;
