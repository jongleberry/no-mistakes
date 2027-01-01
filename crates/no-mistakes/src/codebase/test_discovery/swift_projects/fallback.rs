use super::super::DiscoveryRequest;
use crate::codebase::swift::SwiftFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::SwiftConfig;
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) enum SwiftFallbackDecision {
    Include,
    SkipConfigured,
    SkipUnconfigured,
}

/// Controls whether Swift filename fallback may run outside configured targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) enum SwiftFallbackScope {
    Unrestricted,
    Configured {
        incomplete_roots: Vec<PathBuf>,
        swiftpm_roots: Vec<PathBuf>,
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
        let mut swiftpm_roots = Vec::new();
        let mut incomplete_roots = Vec::new();
        collect_parsed_roots(facts, &mut swiftpm_roots, &mut incomplete_roots);
        collect_missing_configured_roots(
            request.root,
            swift,
            facts,
            &mut swiftpm_roots,
            &mut incomplete_roots,
        );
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
        swiftpm_roots.sort();
        swiftpm_roots.dedup();
        incomplete_roots.sort();
        incomplete_roots.dedup();
        Self::Configured {
            incomplete_roots,
            swiftpm_roots,
        }
    }

    pub(in crate::codebase::test_discovery) fn classify_path(
        &self,
        path: &Path,
    ) -> SwiftFallbackDecision {
        let Self::Configured {
            incomplete_roots,
            swiftpm_roots,
        } = self
        else {
            return SwiftFallbackDecision::Include;
        };
        let normalized = normalize_path(path);
        // Complete Xcode parent folders stay out of `swiftpm_roots` so sibling
        // unconfigured `.xcodeproj` / XcodeGen tests still report a warning.
        let owner = swiftpm_roots
            .iter()
            .chain(incomplete_roots)
            .filter(|root| normalized.starts_with(root.as_path()))
            .max_by_key(|root| root.components().count());
        match owner {
            Some(root) if incomplete_roots.contains(root) => SwiftFallbackDecision::Include,
            Some(_) => SwiftFallbackDecision::SkipConfigured,
            None => SwiftFallbackDecision::SkipUnconfigured,
        }
    }
}

fn collect_parsed_roots(
    facts: &SwiftFactMap,
    swiftpm_roots: &mut Vec<PathBuf>,
    incomplete_roots: &mut Vec<PathBuf>,
) {
    for pkg in &facts.packages {
        let root = normalize_path(&pkg.package_root);
        let incomplete = match &pkg.xcode {
            None => {
                swiftpm_roots.push(root.clone());
                pkg.has_parse_error
                    || pkg
                        .targets
                        .values()
                        .any(|target| target.is_test && target.guessed_root)
                    || !pkg.manifest_gaps.is_empty()
            }
            Some(origin) => {
                let pbx_diag = facts.xcode_diagnostics.iter().any(|diag| {
                    pkg.manifest_paths.iter().any(|manifest| {
                        manifest.file_name().is_some_and(|n| n == "project.pbxproj")
                            && normalize_path(&diag.path) == normalize_path(manifest)
                    })
                });
                origin.has_unresolved_members || pbx_diag
            }
        };
        if incomplete {
            incomplete_roots.push(root);
        }
    }
}

fn collect_missing_configured_roots(
    repo_root: &Path,
    swift: &SwiftConfig,
    facts: &SwiftFactMap,
    swiftpm_roots: &mut Vec<PathBuf>,
    incomplete_roots: &mut Vec<PathBuf>,
) {
    for entry in &swift.packages {
        let key = SwiftConfig::normalize_package_key(entry);
        let pkg_root = normalize_path(&RepoPath::resolve_os_path(repo_root, &key));
        let missing = facts
            .missing_package_roots
            .iter()
            .any(|path| normalize_path(path) == pkg_root)
            || !facts
                .packages
                .iter()
                .any(|pkg| pkg.xcode.is_none() && normalize_path(&pkg.package_root) == pkg_root);
        if missing {
            incomplete_roots.push(pkg_root.clone());
        }
        swiftpm_roots.push(pkg_root);
    }
    for container in &swift.xcode.projects {
        let proj = normalize_path(&RepoPath::resolve_os_path(
            repo_root,
            container.path.trim_end_matches(['/', '\\']),
        ));
        let parsed = facts.packages.iter().any(|pkg| {
            pkg.xcode
                .as_ref()
                .is_some_and(|origin| normalize_path(&origin.project_path) == proj)
        });
        if !parsed {
            incomplete_roots.push(normalize_path(proj.parent().unwrap_or(&proj)));
        }
    }
    for container in &swift.xcode.workspaces {
        let ws = normalize_path(&RepoPath::resolve_os_path(
            repo_root,
            container.path.trim_end_matches(['/', '\\']),
        ));
        let has_diag = facts
            .xcode_diagnostics
            .iter()
            .any(|diag| normalize_path(&diag.path).starts_with(&ws));
        let has_bound_pkg = facts.packages.iter().any(|pkg| {
            pkg.xcode.as_ref().is_some_and(|origin| {
                origin
                    .bindings
                    .iter()
                    .any(|binding| normalize_path(&binding.container_path) == ws)
            })
        });
        if has_diag || !has_bound_pkg {
            incomplete_roots.push(normalize_path(ws.parent().unwrap_or(&ws)));
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "fallback_tests.rs"]
mod tests;
