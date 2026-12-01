use super::known_rules::known_rule;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn comment_scopes<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    audit_hygiene: bool,
    sources: &SourceStore,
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
    let mut deferred: Vec<(PathBuf, &str)> = Vec::new();
    for rule in &config.rules {
        let mut selected_rule = rule.clone();
        selected_rule.enabled = true;
        let mut selected = super::super::selected_rule_files(root, config, &selected_rule, files)?;
        let enabled = audit_hygiene
            && rule.enabled
            && known_rule(&rule.rule)
            && config.rule_configured(&rule.rule);
        if rule.enabled && rule.rule == super::super::coverage_patch::RULE_ID {
            let all = std::mem::take(&mut selected);
            selected =
                super::super::coverage_patch::narrow_to_changed(sources, root, rule, all.clone());
            if enabled {
                let kept: BTreeSet<_> = selected.iter().collect();
                deferred.extend(
                    all.into_iter()
                        .filter(|file| !kept.contains(file))
                        .map(|file| (file, rule.rule.as_str())),
                );
            }
        }
        for file in selected {
            let rules = scopes.entry(file).or_default();
            if enabled {
                rules.insert(rule.rule.as_str());
            }
        }
    }
    for (file, rule) in deferred {
        if let Some(rules) = scopes.get_mut(&file) {
            rules.insert(rule);
        }
    }
    Ok(scopes)
}
