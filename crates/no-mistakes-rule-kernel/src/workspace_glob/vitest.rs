use super::{expand_brace_ranges, extglob::ExtGlobPattern};
use crate::paths::normalize_glob;
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::sync::Arc;

/// Vitest groups bare parentheses. Workspace patterns keep them literal.
#[derive(Clone)]
pub struct VitestGlobSet {
    plain: GlobSet,
    grouped: Arc<[ExtGlobPattern]>,
}

impl VitestGlobSet {
    pub fn build(patterns: &[String]) -> Result<Self> {
        let mut plain = GlobSetBuilder::new();
        let mut grouped = Vec::new();
        for raw in patterns {
            let pattern = expand_brace_ranges(&normalize_glob(raw));
            if pattern.contains(['(', ')']) {
                grouped.push(ExtGlobPattern::vitest(&pattern)?);
                // Picomatch also accepts an exact string before evaluating its groups.
                plain.add(GlobBuilder::new(&globset::escape(&pattern)).build()?);
            } else {
                plain.add(GlobBuilder::new(&pattern).literal_separator(true).build()?);
            }
        }
        Ok(Self {
            plain: plain.build()?,
            grouped: grouped.into(),
        })
    }

    pub fn is_match(&self, path: &str) -> bool {
        self.plain.is_match(path) || self.grouped.iter().any(|group| group.is_match(path))
    }
}
