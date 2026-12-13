use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The first enabled match owns the path, even if its Git range has no changes.
pub(crate) struct PatchScope<'a>(Vec<&'a PathBuf>);

impl<'a> PatchScope<'a> {
    pub(crate) fn new(files: &'a [PathBuf]) -> Self {
        Self(files.iter().collect())
    }

    pub(crate) fn take(
        &mut self,
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Vec<PathBuf>> {
        let filter = super::super::path_filter::RulePathFilter::new(root, config, rule)?;
        let mut matched = Vec::new();
        self.0.retain(|path| {
            if filter.is_match(path) {
                matched.push((*path).clone());
                false
            } else {
                true
            }
        });
        Ok(matched)
    }
}
