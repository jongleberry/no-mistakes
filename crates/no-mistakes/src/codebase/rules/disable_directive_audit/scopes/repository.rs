use super::{BTreeMap, FileCommentScope, PathBuf, RuleDef};
use crate::codebase::rules;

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
pub(super) fn unrestricted(rule: &RuleDef) -> bool {
    rule.applies_to_repository()
        && rule.projects.is_empty()
        && rule.include.is_empty()
        && rule.exclude.is_empty()
        && rule.rule != rules::COVERAGE_PATCH
        && rule.rule != rules::test_no_duplicate_bodies::RULE_ID
}

#[derive(Default)]
pub(super) struct Repository<'a> {
    files: Option<Vec<PathBuf>>,
    scope: FileCommentScope<'a>,
}

impl<'a> Repository<'a> {
    pub(super) fn select(
        &mut self,
        select: impl FnOnce() -> anyhow::Result<Vec<PathBuf>>,
    ) -> anyhow::Result<&mut FileCommentScope<'a>> {
        if self.files.is_none() {
            self.files = Some(select()?);
        }
        Ok(&mut self.scope)
    }

    pub(super) fn merge(self, scopes: &mut BTreeMap<PathBuf, FileCommentScope<'a>>) {
        for file in self.files.unwrap_or_default() {
            // Even a disabled application establishes a scope for unknown directives.
            let scope = scopes.entry(file).or_default();
            scope.enabled.extend(self.scope.enabled.iter().copied());
            scope
                .selector_skipped
                .extend(self.scope.selector_skipped.iter().copied());
        }
    }
}
