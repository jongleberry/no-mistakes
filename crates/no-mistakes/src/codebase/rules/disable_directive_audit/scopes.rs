mod repository;
use super::known_rules::known_rule;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};
use anyhow::Result;
use no_mistakes_testing_engine::coverage_patch::CoveragePatchRuleOptions;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct FileCommentScope<'a> {
    pub(super) unknown_only: bool,
    pub(super) duplicate_body_only: bool,
    pub(super) enabled: BTreeSet<&'a str>,
    pub(super) skipped: BTreeSet<&'a str>,
    pub(super) selector_skipped: BTreeSet<&'a str>,
}

pub(super) fn comment_scopes<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    audit_candidates: &[PathBuf],
    mut select_files: impl FnMut(&Path, &NoMistakesConfig, &RuleDef, &[PathBuf]) -> Result<Vec<PathBuf>>,
    session: Option<&AnalysisSession>,
    exclusions: &SelectorExclusions<'_>,
) -> Result<BTreeMap<PathBuf, FileCommentScope<'a>>> {
    if config.rules.is_empty() {
        let scope = RuleDef {
            scope: config.projects.is_empty().then_some(RuleScope::Repository),
            projects: config.projects.keys().cloned().collect(),
            ..RuleDef::default()
        };
        return Ok(select_files(root, config, &scope, files)?
            .into_iter()
            .map(|file| (file, FileCommentScope::default()))
            .collect());
    }

    let audit_hygiene = config.audits_disable_directives();
    let mut scopes: BTreeMap<_, FileCommentScope<'_>> = BTreeMap::new();
    let mut audit_only_files = BTreeSet::new();
    let mut patch_scope = super::super::coverage_patch::PatchScope::new(files);
    let mut skipped_coverage_patch = Vec::new();
    let mut repository = repository::Repository::default();
    let mut application_indices = BTreeMap::new();
    for rule in &config.rules {
        let id = rule.rule.as_str();
        let index = application_indices.entry(id).or_insert(0);
        *index += 1;
        let selector_skipped = exclusions.rules.contains(id)
            || exclusions
                .applications
                .get(id)
                .is_some_and(|indices| indices.contains(index));
        let mut selected_rule = rule.clone();
        selected_rule.enabled = true;
        if rule.selector_skipped && !rule.include.is_empty() {
            audit_only_files.extend(reopened_comment_files(
                root,
                config,
                &selected_rule,
                audit_candidates,
            )?);
        }
        let enabled = audit_hygiene && rule.enabled && known_rule(id) && config.rule_configured(id);
        let mut select = || select_files(root, config, &selected_rule, files);
        if repository::unrestricted(&selected_rule) {
            let scope = repository.select(select)?;
            scope.record(id, enabled, selector_skipped);
            continue;
        }
        let selected = if id == super::super::COVERAGE_PATCH && !selector_skipped {
            let paths = if rule.enabled && config.rule_has_effective_target(rule) {
                patch_scope.take(root, config, rule)?
            } else {
                select()?
            };
            let (changed, glob_selected) =
                coverage_patch_comment_files(root, rule, paths, session)?;
            if enabled {
                skipped_coverage_patch.extend(glob_selected);
            }
            changed
        } else {
            select()?
        };
        for file in selected {
            scopes
                .entry(file)
                .or_default()
                .record(id, enabled, selector_skipped);
        }
    }
    repository.merge(&mut scopes);
    for file in skipped_coverage_patch {
        if let Some(scope) = scopes.get_mut(&file) {
            scope.skipped.insert(super::super::COVERAGE_PATCH);
        }
    }
    for file in audit_only_files {
        scopes.entry(file).or_insert_with(|| FileCommentScope {
            unknown_only: true,
            ..FileCommentScope::default()
        });
    }
    Ok(scopes)
}

pub(super) fn selector_skipped_paths(
    scopes: BTreeMap<PathBuf, FileCommentScope<'_>>,
) -> BTreeMap<PathBuf, super::SharedRules> {
    // Many files share repository selectors. Own each distinct set only once.
    let mut shared = BTreeMap::new();
    scopes
        .into_iter()
        .filter(|(_, scope)| !scope.selector_skipped.is_empty())
        .map(|(file, scope)| {
            let rules = shared
                .entry(scope.selector_skipped)
                .or_insert_with_key(|ids| {
                    std::sync::Arc::new(ids.iter().copied().map(str::to_owned).collect())
                });
            (file, std::sync::Arc::clone(rules))
        })
        .collect()
}

fn reopened_comment_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    candidates: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    use super::super::target_roots::{file_allowed_by_roots_and_skip, skip_dir_set, target_roots};
    let mut roots = target_roots(root, config, rule);
    let mut preserved = Vec::new();
    for base in std::iter::once(root).chain(roots.iter().map(PathBuf::as_path)) {
        for include in &rule.include {
            crate::check_discovery::preserved_roots::push_include_preserved_roots_from_files(
                &mut preserved,
                base,
                include,
                &config.filesystem.skip_directories,
                candidates,
            );
        }
    }
    roots.extend(preserved);
    let skip = skip_dir_set(config);
    let filter = super::super::path_filter::RulePathFilter::new(root, config, rule)?;
    Ok(candidates
        .iter()
        .filter(|path| {
            file_allowed_by_roots_and_skip(root, &skip, path, &roots) && filter.is_match(path)
        })
        .cloned()
        .collect())
}

fn coverage_patch_comment_files(
    root: &Path,
    rule: &RuleDef,
    selected: Vec<PathBuf>,
    session: Option<&AnalysisSession>,
) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    if selected.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let Ok(options) = rule
        .strict_rule_options::<CoveragePatchRuleOptions>()
        .and_then(CoveragePatchRuleOptions::validate)
    else {
        return Ok((Vec::new(), selected));
    };
    let Ok(changed) = super::super::coverage_patch::changed_lines_for_paths(
        root,
        super::super::changed_lines::ChangedLinesSpec {
            base: &options.base,
            head: options.head.as_deref(),
            ignore_whitespace_eol: options.ignore_whitespace_eol,
        },
        &selected,
        session,
    ) else {
        return Ok((Vec::new(), selected));
    };
    let changed_files = selected
        .iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            changed
                .get(&rel)
                .is_some_and(|lines| !lines.added.is_empty())
        })
        .cloned()
        .collect();
    Ok((changed_files, selected))
}
