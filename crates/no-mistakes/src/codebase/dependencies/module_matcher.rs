use super::EdgeKind;
use anyhow::Result;
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

/// Matches external module specifiers against glob patterns.
///
/// NuGet package IDs are case-insensitive, so `DotnetProjectDependency` module
/// edges also match case-insensitively without changing case semantics for
/// unrelated module ecosystems.
pub(crate) struct ModuleGlobMatcher {
    exact: GlobSet,
    case_insensitive: GlobSet,
}

impl ModuleGlobMatcher {
    pub(crate) fn new(patterns: &[String]) -> Result<Option<Self>> {
        if patterns.is_empty() {
            return Ok(None);
        }
        let mut exact = GlobSetBuilder::new();
        let mut case_insensitive = GlobSetBuilder::new();
        for pattern in patterns {
            exact.add(Glob::new(pattern)?);
            case_insensitive.add(GlobBuilder::new(pattern).case_insensitive(true).build()?);
        }
        Ok(Some(Self {
            exact: exact.build()?,
            case_insensitive: case_insensitive.build()?,
        }))
    }

    pub(crate) fn matched_via(&self, specifier: &str, via: &[EdgeKind]) -> Option<Vec<EdgeKind>> {
        if self.exact.is_match(specifier) {
            return Some(via.to_vec());
        }
        if via.contains(&EdgeKind::DotnetProjectDependency)
            && self.case_insensitive.is_match(specifier)
        {
            return Some(vec![EdgeKind::DotnetProjectDependency]);
        }
        None
    }
}

#[cfg(test)]
#[path = "module_matcher_tests.rs"]
mod tests;
