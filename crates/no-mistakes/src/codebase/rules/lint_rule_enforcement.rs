use super::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::{ensure, Result};
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

mod config;
mod directives;
mod prerequisites;
#[doc(hidden)]
pub use prerequisites::coalesce;
pub(super) use prerequisites::covered_files;

pub const RULE_ID: &str = "lint-rule-enforcement";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Linter {
    Oxlint,
    Eslint,
    #[serde(rename = "eslint-legacy")]
    Legacy,
    Biome,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    linter: Option<Linter>,
    config_file: PathBuf,
    required_rules: BTreeSet<String>,
}

impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        let Some(linter) = self.linter else {
            anyhow::bail!("{RULE_ID}: set linter to eslint, eslint-legacy, biome or oxlint");
        };
        ensure!(
            relative_path(&self.config_file),
            "{RULE_ID}: configFile must be repository-relative"
        );
        let supported = config::supported_rules(linter);
        ensure!(
            !self.required_rules.is_empty()
                && self.required_rules.iter().all(|id| {
                    let id = match linter {
                        Linter::Oxlint => config::canonical_rule(id),
                        _ => id,
                    };
                    supported.contains(&id)
                }),
            "{RULE_ID}: requiredRules must use supported lint rule IDs: {}",
            supported.join(", ")
        );
        Ok(())
    }
}

fn relative_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::CurDir | Component::Normal(_)))
        && !path.as_os_str().as_encoded_bytes().contains(&b'\\')
        && !path.as_os_str().as_encoded_bytes().contains(&b':')
}

pub(crate) fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<BTreeSet<PathBuf>> {
    let mut selected = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        selected.extend(
            super::path_filter::filter_rule_files(root, config, rule, files)?
                .into_iter()
                .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
                .map(|path| crate::codebase::ts_resolver::normalize_path(&path)),
        );
    }
    Ok(selected)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let paths = Arc::new(required_files(root, config, files)?);
    let plan = crate::codebase::check_facts::CheckFactPlan {
        lint_suppression_paths: Arc::clone(&paths),
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            paths.iter().cloned().collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    let mut findings = check_prepared(root, config, files, &sources, Some(&facts))?;
    super::suppression::suppress_rule_findings_with_sources(root, &mut findings, &sources);
    Ok(findings)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    let dependencies = if config.rule_applications(RULE_ID).is_empty() {
        Default::default()
    } else {
        super::vitest_default_excludes::fallback_files(root, config, files, facts)?
    };
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        let paths = super::path_filter::filter_rule_files(root, config, application, files)?;
        let lint = config::load(root, &options, sources);
        let mut batch: Vec<_> = paths.par_iter()
            .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
            .flat_map_iter(|path| {
                let path = crate::codebase::ts_resolver::normalize_path(path);
                let file = relative_slash_path(root, &path);
                let lint = &lint;
                let options = &options;
                let dependencies = &dependencies;
                options.required_rules.iter().filter_map(move |id| {
                    let (lint_line, detail) = match lint {
                        Ok(config) => unproven(config, &file, id, &path, facts)?,
                        Err(_) => (1, "the selected lint configuration could not be proven statically"),
                    };
                    let config_file = RepoPath::slash_portable_display(&options.config_file);
                    Some(RuleFinding {
                        rule: RULE_ID.into(),
                        file: file.clone(),
                        line: lint_line,
                        message: format!("Required lint rule `{id}` is unproven: {detail}. Enable it at error for this file in {config_file} and remove any suppression."),
                        import: Some(config_file),
                        target: Some(id.clone()),
                        causes: prerequisites::causes(id, &path, &file, dependencies), uncovered_lines: Vec::new()
                    })
                })
            }).collect();
        findings.append(&mut batch);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn unproven(
    config: &config::StaticConfig,
    file: &str,
    id: &str,
    path: &Path,
    facts: Option<&CheckFactMap>,
) -> Option<(usize, &'static str)> {
    use super::forbidden_lint_suppressions::Suppression;
    if !config.enforces(file, id) {
        return Some((1, "the rule is not enabled at error for this file"));
    }
    let Some(comments) = facts
        .and_then(|facts| facts.ts.get(path))
        .filter(|file| !file.ts.fatal_parse_error)
        .and_then(|file| file.lint_suppressions.as_deref())
        .and_then(|payload| payload.downcast_ref::<Vec<Suppression>>())
    else {
        return Some((1, "the file's lint directives could not be established"));
    };
    comments
        .iter()
        .find(|comment| directives::may_disable(config, comment, id))
        .map(|comment| {
            (
                comment.line,
                "a lint directive may suppress or override the rule",
            )
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
