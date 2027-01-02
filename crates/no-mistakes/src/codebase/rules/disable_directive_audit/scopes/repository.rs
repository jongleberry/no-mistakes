use super::{BTreeMap, FileCommentScope, NoMistakesConfig, Path, PathBuf, RuleDef, RuleScope};
use crate::codebase::rules;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::target_roots::{
    file_allowed_by_roots_and_skip, skip_dir_set, target_roots,
};

impl<'a> FileCommentScope<'a> {
    pub(super) fn record(&mut self, id: &'a str, enabled: bool, selector_skipped: bool) {
        if enabled {
            self.enabled.insert(id);
        } else if selector_skipped {
            self.selector_skipped.insert(id);
        }
    }
}

// These applications all use the same inventory, root and directory skips.
// Patch coverage has a diff filter and duplicate bodies allow external projects.
fn repository_only(rule: &RuleDef) -> bool {
    rule.scope == Some(RuleScope::Repository)
        && rule.projects.is_empty()
        && rule.rule != rules::COVERAGE_PATCH
        && rule.rule != rules::test_no_duplicate_bodies::RULE_ID
}

pub(super) struct Repository<'a> {
    unrestricted: bool,
    files: Option<Vec<PathBuf>>,
    scope: FileCommentScope<'a>,
    filtered: Vec<(RulePathFilter, FileCommentScope<'a>)>,
}

impl<'a> Repository<'a> {
    pub(super) fn new(config: &NoMistakesConfig) -> Self {
        // A disabled application also establishes a scope for unknown directives.
        let unrestricted = config.rules.iter().any(|rule| {
            repository_only(rule) && rule.include.is_empty() && rule.exclude.is_empty()
        });
        Self {
            unrestricted,
            files: None,
            scope: FileCommentScope::default(),
            filtered: Vec::new(),
        }
    }

    pub(super) fn select(
        &mut self,
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        select: impl FnOnce() -> anyhow::Result<Vec<PathBuf>>,
    ) -> anyhow::Result<Option<&mut FileCommentScope<'a>>> {
        if !self.unrestricted || !repository_only(rule) {
            return Ok(None);
        }
        if !rule.include.is_empty() || !rule.exclude.is_empty() {
            // Compile in configuration order to preserve the first glob error.
            let filter = RulePathFilter::new(root, config, rule)?;
            self.filtered.push((filter, FileCommentScope::default()));
            return Ok(self.filtered.last_mut().map(|(_, scope)| scope));
        }
        if self.files.is_none() {
            self.files = Some(select()?);
        }
        Ok(Some(&mut self.scope))
    }

    pub(super) fn merge(self, scopes: &mut BTreeMap<PathBuf, FileCommentScope<'a>>) {
        use std::collections::btree_map::Entry;
        for file in self.files.unwrap_or_default() {
            let mut merged = self.scope.clone();
            for (filter, extra) in &self.filtered {
                if filter.is_match(&file) {
                    merged.enabled.extend(&extra.enabled);
                    merged.selector_skipped.extend(&extra.selector_skipped);
                }
            }
            match scopes.entry(file) {
                Entry::Vacant(entry) => {
                    entry.insert(merged);
                }
                Entry::Occupied(mut entry) => {
                    let scope = entry.get_mut();
                    scope.enabled.extend(merged.enabled);
                    scope.selector_skipped.extend(merged.selector_skipped);
                }
            }
        }
    }
}

pub(super) struct Reopened {
    roots: Vec<PathBuf>,
    filter: RulePathFilter,
}

impl Reopened {
    pub(super) fn new(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        candidates: &[PathBuf],
    ) -> anyhow::Result<Self> {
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

        Ok(Self {
            roots,
            filter: RulePathFilter::new(root, config, rule)?,
        })
    }
}

// Reopened files only supply unknown-directive checks where no rule already
// owns the path. Preserve roots from the full inventory before narrowing it.
pub(super) fn add_reopened(
    root: &Path,
    config: &NoMistakesConfig,
    candidates: &[PathBuf],
    reopened: &[Reopened],
    scopes: &mut BTreeMap<PathBuf, FileCommentScope<'_>>,
) {
    if reopened.is_empty() {
        return;
    }
    let skip = skip_dir_set(config);
    for path in candidates {
        if !scopes.contains_key(path)
            && reopened.iter().any(|rule| {
                file_allowed_by_roots_and_skip(root, &skip, path, &rule.roots)
                    && rule.filter.is_match(path)
            })
        {
            scopes.insert(
                path.clone(),
                FileCommentScope {
                    unknown_only: true,
                    ..FileCommentScope::default()
                },
            );
        }
    }
}
