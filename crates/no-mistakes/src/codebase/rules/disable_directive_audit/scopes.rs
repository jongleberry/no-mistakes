use super::known_rules::known_rule;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};
use anyhow::Result;
use no_mistakes_rules_quality::coverage_patch::CoveragePatchRuleOptions;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn comment_scopes<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    audit_hygiene: bool,
    session: Option<&AnalysisSession>,
) -> Result<BTreeMap<PathBuf, BTreeSet<&'a str>>> {
    if config.rules.is_empty() {
        let scope = RuleDef {
            scope: config.projects.is_empty().then_some(RuleScope::Repository),
            projects: config.projects.keys().cloned().collect(),
            ..RuleDef::default()
        };
        return Ok(
            super::super::selected_rule_files(root, config, &scope, files)?
                .into_iter()
                .map(|file| (file, BTreeSet::new()))
                .collect(),
        );
    }

    let mut scopes: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for rule in &config.rules {
        let mut selected_rule = rule.clone();
        selected_rule.enabled = true;
        let selected = if rule.rule == super::super::COVERAGE_PATCH {
            coverage_patch_comment_files(root, config, rule, &selected_rule, files, session)?
        } else {
            super::super::selected_rule_files(root, config, &selected_rule, files)?
        };
        let enabled = audit_hygiene
            && rule.enabled
            && known_rule(&rule.rule)
            && config.rule_configured(&rule.rule);
        for file in selected {
            let rules = scopes.entry(file).or_default();
            if enabled {
                rules.insert(rule.rule.as_str());
            }
        }
    }
    Ok(scopes)
}

fn coverage_patch_comment_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    selected_rule: &RuleDef,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
) -> Result<Vec<PathBuf>> {
    let selected = super::super::selected_rule_files(root, config, selected_rule, files)?;
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    let Ok(options) = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()
        .and_then(CoveragePatchRuleOptions::validate)
    else {
        return Ok(Vec::new());
    };
    let Ok(changed) = super::super::coverage_patch::changed_lines_for_paths(
        root,
        &options.base,
        &selected,
        session,
    ) else {
        return Ok(Vec::new());
    };
    Ok(selected
        .into_iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            changed
                .get(&rel)
                .is_some_and(|lines| !lines.added.is_empty())
        })
        .collect())
}
