use super::file_matching::{configured_includes, matching_files};
use super::host::ActionsRuleHost;
use crate::action_input_policy::{policy, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::validate_options::{finish, format_invalid_option};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod scan;

#[cfg(test)]
mod tests;

const DEFAULT_INCLUDE: &[&str] = &[
    ".github/workflows/**/*.yml",
    ".github/workflows/**/*.yaml",
    ".github/actions/**/action.yml",
    ".github/actions/**/action.yaml",
];

pub fn collect_config_errors(
    host: &impl ActionsRuleHost,
    config_path: Option<&Path>,
    errors: &mut Vec<String>,
) {
    host.collect_config_errors(
        config_path,
        RULE_ID,
        &|rule| collect_application_errors(host, rule),
        errors,
    );
}

pub fn collect_application_errors(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let mut app_errors = BTreeSet::new();
    if let Err(error) = host.rule_path_filter(rule) {
        app_errors.insert(format!("{error:#}"));
    }
    let opts = rule.strict_rule_options::<Options>()?;
    for pattern in &opts.include {
        if let Err(error) = globset::Glob::new(pattern.trim_start_matches("./")) {
            app_errors.insert(format_invalid_option(
                RULE_ID,
                "include",
                pattern,
                format_args!("a valid glob ({error})"),
            ));
        }
    }
    policy::collect_errors(opts, &mut app_errors);
    Ok(app_errors)
}

pub fn check_with_files_and_sources(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut errors = Vec::new();
    collect_config_errors(host, None, &mut errors);
    finish(errors)?;
    let root = host.root();
    let mut findings = Vec::new();
    for rule in host.rule_applications(RULE_ID) {
        let mut opts = policy::compile(rule.try_rule_options()?)?;
        if opts.actions.is_empty() {
            continue;
        }
        opts.target_roots = host.target_roots(rule);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| host.allowed_by_roots_and_skip(path, &opts.target_roots))
            .cloned()
            .collect();
        let files = host.filter_rule_files(rule, &files)?;
        if files.is_empty() {
            continue;
        }
        let include = configured_includes(opts.include.clone(), DEFAULT_INCLUDE);
        let files = matching_files(root, &include, &files, &opts.target_roots)?;
        findings.extend(scan_files(host, &opts, &files, defer_suppression));
    }
    sort_findings(&mut findings);
    Ok(findings)
}

fn scan_files(
    host: &impl ActionsRuleHost,
    opts: &policy::Compiled,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    files
        .par_iter()
        .flat_map(|path| scan::check_file(host, path, opts, defer_suppression))
        .collect()
}
