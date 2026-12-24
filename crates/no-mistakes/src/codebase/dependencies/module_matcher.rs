use super::EdgeKind;
use crate::codebase::ts_resolver::alternate_node_builtin_specifier;
use anyhow::Result;
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

fn is_js_import_edge(kind: &EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::RequireResolve
    )
}

/// Matches external module specifiers against glob patterns.
///
/// NuGet package IDs are case-insensitive, so `DotnetProjectDependency` module
/// edges also match case-insensitively without changing case semantics for
/// unrelated module ecosystems. When constructed with
/// [`ModuleGlobMatcher::new_with_node_builtin_aliases`] for
/// `forbidden-dependencies`, JS/TS import edges also treat `node:<builtin>` and
/// `<builtin>` as aliases for bare-importable Node built-ins without treating
/// packages as built-ins.
pub(crate) struct ModuleGlobMatcher {
    exact: GlobSet,
    case_insensitive: GlobSet,
    node_builtin_aliases: bool,
}

impl ModuleGlobMatcher {
    pub(crate) fn new(patterns: &[String]) -> Result<Option<Self>> {
        Self::build(patterns, false)
    }

    pub(crate) fn new_with_node_builtin_aliases(patterns: &[String]) -> Result<Option<Self>> {
        Self::build(patterns, true)
    }

    fn build(patterns: &[String], node_builtin_aliases: bool) -> Result<Option<Self>> {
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
            node_builtin_aliases,
        }))
    }

    pub(crate) fn matched_via(&self, specifier: &str, via: &[EdgeKind]) -> Option<Vec<EdgeKind>> {
        if self.exact.is_match(specifier) {
            return Some(via.to_vec());
        }
        let mut matched = Vec::new();
        if self.node_builtin_aliases
            && via.iter().any(is_js_import_edge)
            && alternate_node_builtin_specifier(specifier)
                .is_some_and(|alt| self.exact.is_match(&alt))
        {
            matched.extend(via.iter().copied().filter(is_js_import_edge));
        }
        if via.contains(&EdgeKind::DotnetProjectDependency)
            && self.case_insensitive.is_match(specifier)
            && !matched.contains(&EdgeKind::DotnetProjectDependency)
        {
            matched.push(EdgeKind::DotnetProjectDependency);
        }
        (!matched.is_empty()).then_some(matched)
    }
}

#[cfg(test)]
#[path = "module_matcher_tests.rs"]
mod tests;
