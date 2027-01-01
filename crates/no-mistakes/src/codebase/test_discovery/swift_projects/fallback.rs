#[path = "fallback_coverage.rs"]
mod coverage;

use super::super::DiscoveryRequest;
use crate::codebase::testing_analysis::discovered_tests::UnconfiguredSwiftTest;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::ConfigProject;
use coverage::{collect_missing_configured_roots, collect_parsed_roots, PackageCoverage};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) enum SwiftFallbackDecision {
    Include,
    SkipConfigured,
    SkipUnconfigured(Option<PathBuf>),
}

/// Controls whether Swift filename fallback may run outside configured targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) enum SwiftFallbackScope {
    Unrestricted,
    Configured {
        incomplete_roots: Vec<PathBuf>,
        complete_packages: BTreeMap<PathBuf, PackageCoverage>,
        xcode_configured: PackageCoverage,
    },
}

impl SwiftFallbackScope {
    pub(in crate::codebase::test_discovery) fn for_request(
        request: &DiscoveryRequest<'_>,
        projects: &[ConfigProject],
    ) -> Self {
        let swift = &request.config.tests.swift;
        if projects.is_empty()
            && swift.packages.is_empty()
            && swift.xcode.is_empty()
            && swift.projects.is_empty()
        {
            return Self::Unrestricted;
        }
        let Some(facts) = request.swift_facts else {
            return Self::Unrestricted;
        };
        let mut complete_packages = BTreeMap::new();
        let mut xcode_configured = PackageCoverage::default();
        let mut incomplete_roots = Vec::new();
        collect_parsed_roots(
            facts,
            &mut complete_packages,
            &mut xcode_configured,
            &mut incomplete_roots,
        );
        collect_missing_configured_roots(request.root, swift, facts, &mut incomplete_roots);
        for diag in &facts.xcode_diagnostics {
            if diag
                .path
                .file_name()
                .is_some_and(|n| n == "project.pbxproj" || n == "contents.xcworkspacedata")
            {
                if let Some(folder) = diag.path.parent().and_then(Path::parent) {
                    incomplete_roots.push(normalize_path(folder));
                }
            }
        }
        incomplete_roots.sort();
        incomplete_roots.dedup();
        Self::Configured {
            incomplete_roots,
            complete_packages,
            xcode_configured,
        }
    }

    pub(in crate::codebase::test_discovery) fn classify_path(
        &self,
        path: &Path,
    ) -> SwiftFallbackDecision {
        let Self::Configured {
            incomplete_roots,
            complete_packages,
            xcode_configured,
        } = self
        else {
            return SwiftFallbackDecision::Include;
        };
        let normalized = normalize_path(path);
        // Complete Xcode parent folders stay out of `complete_packages` so sibling
        // unconfigured `.xcodeproj` / XcodeGen tests still report a warning.
        let owner = complete_packages
            .keys()
            .chain(incomplete_roots)
            .filter(|root| normalized.starts_with(root.as_path()))
            .max_by_key(|root| root.components().count());
        match owner {
            Some(root) if incomplete_roots.contains(root) => SwiftFallbackDecision::Include,
            Some(root) => {
                if xcode_configured.covers(&normalized)
                    || complete_packages
                        .get(root)
                        .is_some_and(|coverage| coverage.covers(&normalized))
                {
                    SwiftFallbackDecision::SkipConfigured
                } else {
                    SwiftFallbackDecision::SkipUnconfigured(Some(root.clone()))
                }
            }
            None if xcode_configured.covers(&normalized) => SwiftFallbackDecision::SkipConfigured,
            None => SwiftFallbackDecision::SkipUnconfigured(None),
        }
    }
}

// `Some(true)` = excluded by manifest/policy; `Some(false)` = inside resolved test root only.
pub(in crate::codebase::test_discovery) fn swift_target_covers(
    project: &ConfigProject,
    filter: &super::super::filters::ProjectTestFilter,
    rel: &str,
) -> Option<bool> {
    project.runner_project_arg.as_ref()?;
    if filter.excludes(rel) {
        return Some(true);
    }
    project
        .scope
        .as_deref()
        .is_some_and(|scope| Path::new(rel).starts_with(scope))
        .then_some(false)
}

pub(in crate::codebase::test_discovery) fn allow_fallback(
    scope: Option<&SwiftFallbackScope>,
    path: &Path,
    rel: &str,
    matched: bool,
    in_swift_target_root: bool,
    unconfigured: &mut Vec<UnconfiguredSwiftTest>,
) -> bool {
    if crate::codebase::swift::is_swift_manifest_file(path) {
        return false;
    }
    let candidate =
        matched || (rel.ends_with(".swift") && (in_swift_target_root || rel.starts_with("Tests/")));
    if !candidate {
        return false;
    }
    match scope.map_or(SwiftFallbackDecision::Include, |s| s.classify_path(path)) {
        SwiftFallbackDecision::Include => matched,
        SwiftFallbackDecision::SkipConfigured => false,
        SwiftFallbackDecision::SkipUnconfigured(package_root) => {
            unconfigured.push(UnconfiguredSwiftTest {
                path: path.to_path_buf(),
                package_root,
            });
            false
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "fallback_tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "fallback_coverage_tests.rs"]
mod coverage_tests;
