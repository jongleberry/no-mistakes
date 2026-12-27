use super::{path_filter::RulePathFilter, RuleFinding};
use crate::{
    codebase::{
        check_facts::CheckFactMap,
        ts_source::{relative_slash_path, SourceStore},
    },
    config::v2::NoMistakesConfig,
};
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};
mod comments;
mod csharp;
pub(in crate::codebase::rules) mod options;
mod swift;
pub(crate) use comments::{collect_opaque, Suppression};
pub const RULE_ID: &str = "forbidden-lint-suppressions";

pub(crate) fn is_supported_source(path: &Path) -> bool {
    crate::codebase::dependencies::extract::is_indexable(path)
        || csharp::is_csharp_source(path)
        || swift::is_swift_source(path)
}

pub(crate) fn collect_non_ts_opaque(
    path: &Path,
    source: &str,
    attributes: bool,
) -> (Box<dyn std::any::Any + Send + Sync>, Option<String>) {
    let (items, error) = if csharp::is_csharp_source(path) {
        csharp::collect_selected(source, attributes)
    } else if swift::is_swift_source(path) {
        swift::collect(source)
    } else {
        (Vec::new(), None)
    };
    (Box::new(items), error)
}

/// Exact configured scope, shared by fact preparation and finding projection.
#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let applications = config.rule_applications(RULE_ID);
    let mut selected = super::lint_rule_enforcement::required_files(root, config, files)?;
    if applications.is_empty() {
        return Ok(Arc::new(selected));
    }
    let (root, files) = normalized_inputs(root, files);
    let root = root.as_path();
    for rule in applications {
        let options: options::Options = rule.try_rule_options()?;
        selected.extend(application_files(root, config, rule, &options, &files)?);
    }
    Ok(Arc::new(selected))
}

pub(crate) mod attribute_paths;
mod selection;
use selection::application_files;

// Candidate paths are shared across applications. An explicit include in
// one application must not reopen a skipped directory for an implicit scope.
pub(super) fn application_files_with_inferred(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    options: &options::Options,
    files: &[PathBuf],
    inferred: &mut crate::codebase::config::InferredRoots,
) -> Result<Vec<PathBuf>> {
    let matcher = options.validate()?;
    let filter = RulePathFilter::new_with_inferred(root, config, rule, inferred)?;
    let roots = selection::roots(root, config, rule, inferred);
    let skip = super::skip_dir_set(config);
    Ok(files
        .iter()
        .filter(|path| {
            is_supported_source(path)
                && filter.is_match(path)
                && matcher.is_match(&relative_slash_path(root, path))
                && (!rule.include.is_empty()
                    || super::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
        })
        .cloned()
        .collect())
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let plan = crate::codebase::check_facts::CheckFactPlan {
        csharp_attribute_paths: attribute_paths::selected(root, config, files)?,
        lint_suppression_paths: required_files(root, config, files)?,
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            plan.lint_suppression_paths.iter().cloned().collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    check_prepared(root, config, files, &sources, Some(&facts), false)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&CheckFactMap>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let (root, files) = normalized_inputs(root, files);
    let root = root.as_path();
    let files = files.as_slice();
    let batches: Result<Vec<Vec<RuleFinding>>> = config.rule_applications(RULE_ID).into_par_iter().map(|rule| {
        let options: options::Options = rule.try_rule_options()?;
        let files = application_files(root, config, rule, &options, files)?;
        let mut findings = Vec::new();
        for path in &files {
            let file = relative_slash_path(root, path);
            let comments = facts
                .and_then(|facts| facts.lint_suppressions_payload(path))
                .and_then(|payload| payload.downcast_ref::<Vec<Suppression>>())
                .map(Vec::as_slice)
                .with_context(|| format!("{RULE_ID}: missing prepared comment facts for {file}"))?;
            for comment in comments.iter().filter(|c| options.enabled(&c.directive)) {
                let targets = finding_targets(comment, &options);
                for target in targets {
                    let explanation = options.message.as_deref().unwrap_or("These lint rules must remain enforced; remove the suppression and fix the underlying code.");
                    findings.push(RuleFinding { causes: Vec::new(), rule: RULE_ID.into(), file: file.clone(), line: comment.line,
                        message: format!("{file}:{}: `{}` disables forbidden rule `{target}`. {explanation}", comment.line, comment.directive),
                        import: None, target: Some(target.into()), uncovered_lines: Vec::new() });
                }
            }
        }
        if !defer_suppression { super::suppression::suppress_rule_findings_with_sources(root, &mut findings, sources); }
        Ok(findings)
    }).collect();
    let mut findings: Vec<_> = batches?.into_iter().flatten().collect();
    super::sort_findings(&mut findings);
    Ok(findings)
}
// Normalize at the rule boundary; strict prepared maps keep one canonical key.
fn normalized_inputs(root: &Path, files: &[PathBuf]) -> (PathBuf, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files = files
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    (root, files)
}

fn finding_targets<'a>(comment: &'a Suppression, options: &options::Options) -> Vec<&'a str> {
    if comment.directive.starts_with('@') {
        return vec![&comment.directive];
    }
    if comment.rules.is_empty() {
        return if options.ban_blanket_disable {
            vec!["*"]
        } else {
            Vec::new()
        };
    }
    let mut targets: Vec<&str> = comment
        .rules
        .iter()
        .filter(|v| options.banned(&comment.directive, v))
        .map(String::as_str)
        .collect();
    if options.ban_blanket_disable
        && comment.directive.starts_with("swiftlint:disable")
        && comment.rules.iter().any(|v| v == "all")
        && !targets.contains(&"all")
    {
        targets.push("*");
    }
    targets
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod native_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
