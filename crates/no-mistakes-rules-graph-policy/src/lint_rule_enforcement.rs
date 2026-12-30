use anyhow::{ensure, Result};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::{self, RuleFinding};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

mod config;
use config::Shortfall;
mod directives;
mod prerequisites;
pub use prerequisites::{coalesce, covered_files};

pub const RULE_ID: &str = "lint-rule-enforcement";

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>()?.validate()
}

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

pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<BTreeSet<PathBuf>> {
    let mut selected = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        selected.extend(
            rules::path_filter::filter_rule_files(root, config, rule, files)?
                .into_iter()
                .filter(|path| {
                    no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                })
                .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(&path)),
        );
    }
    Ok(selected)
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = rules::source_store_for_files(files);
    let paths = Arc::new(required_files(root, config, files)?);
    let plan = no_mistakes_core::codebase::check_facts::CheckFactPlan {
        lint_suppression_paths: Arc::clone(&paths),
        ..Default::default()
    };
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            paths.iter().cloned().collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    let mut findings = check_prepared(root, config, files, &sources, Some(&facts))?;
    rules::suppression::suppress_rule_findings_with_sources(root, &mut findings, &sources);
    Ok(findings)
}

pub fn check_prepared(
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
        rules::vitest_default_excludes::fallback_files(root, config, files, facts)?
    };
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        let paths = rules::path_filter::filter_rule_files(root, config, application, files)?;
        let lint = config::load(root, &options, sources);
        let mut batch: Vec<_> = paths
            .par_iter()
            .filter(|path| no_mistakes_core::codebase::dependencies::extract::is_indexable(path))
            .flat_map_iter(|path| {
                let path = no_mistakes_core::codebase::ts_resolver::normalize_path(path);
                let file = relative_slash_path(root, &path);
                let lint = &lint;
                let options = &options;
                let dependencies = &dependencies;
                options.required_rules.iter().filter_map(move |id| {
                    let (lint_line, detail) = match lint {
                        Ok(config) => unproven(config, &file, id, &path, facts)?,
                        Err(_) => (
                            1,
                            Shortfall::Other(
                                "the selected lint configuration could not be proven statically",
                            ),
                        ),
                    };
                    let config_file = RepoPath::slash_portable_display(&options.config_file);
                    Some(RuleFinding {
                        rule: RULE_ID.into(),
                        file: file.clone(),
                        line: lint_line,
                        message: detail.message(id, &config_file),
                        import: Some(config_file),
                        target: Some(id.clone()),
                        causes: prerequisites::causes(id, &path, &file, dependencies),
                        uncovered_lines: Vec::new(),
                    })
                })
            })
            .collect();
        findings.append(&mut batch);
    }
    rules::sort_findings(&mut findings);
    Ok(findings)
}

fn unproven(
    config: &config::StaticConfig,
    file: &str,
    id: &str,
    path: &Path,
    facts: Option<&CheckFactMap>,
) -> Option<(usize, Shortfall)> {
    if let Some(detail) = config.level(file, id).shortfall() {
        return Some((1, detail));
    }
    directives::shortfall(config, id, path, facts)
}

#[cfg(test)]
mod tests;
