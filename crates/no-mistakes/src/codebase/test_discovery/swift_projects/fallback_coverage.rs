use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::SwiftConfig;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) struct PackageCoverage {
    pub(super) members: BTreeSet<PathBuf>,
    pub(super) covered_roots: Vec<PathBuf>,
    pub(super) excluded_paths: Vec<PathBuf>,
    pub(super) explicit_sources: Vec<PathBuf>,
    pub(super) has_guessed_target_root: bool,
}

impl PackageCoverage {
    pub(super) fn extend_swiftpm_package(&mut self, pkg: &SwiftPackageFacts) {
        if pkg.targets.values().any(|target| target.guessed_root) {
            self.has_guessed_target_root = true;
        }
        for target in pkg.targets.values() {
            for member in &target.members {
                self.members.insert(normalize_path(member));
            }
            self.push_target_excludes(target);
            for root in &target.roots {
                let norm_root = normalize_path(root);
                match &target.sources {
                    None => self.covered_roots.push(norm_root),
                    Some(sources) => {
                        for source in sources {
                            self.explicit_sources
                                .push(normalize_path(&norm_root.join(source)));
                        }
                    }
                }
            }
        }
    }

    pub(super) fn extend_xcode_package(&mut self, pkg: &SwiftPackageFacts) {
        for target in pkg.targets.values() {
            for member in &target.members {
                self.members.insert(normalize_path(member));
            }
            self.push_target_excludes(target);
        }
    }

    fn push_target_excludes(&mut self, target: &SwiftTargetFacts) {
        for root in &target.roots {
            let norm_root = normalize_path(root);
            for ex in &target.exclude {
                self.excluded_paths
                    .push(normalize_path(&norm_root.join(ex)));
            }
            for (exclude_root, paths) in &target.root_excludes {
                if normalize_path(exclude_root) == norm_root {
                    for ex in paths {
                        self.excluded_paths
                            .push(normalize_path(&norm_root.join(ex)));
                    }
                }
            }
        }
    }

    pub(super) fn dedup(&mut self) {
        self.covered_roots.sort();
        self.covered_roots.dedup();
        self.excluded_paths.sort();
        self.excluded_paths.dedup();
        self.explicit_sources.sort();
        self.explicit_sources.dedup();
    }

    pub(super) fn covers(&self, normalized: &Path) -> bool {
        self.has_guessed_target_root
            || self.members.contains(normalized)
            || self.covered_roots.iter().any(|r| normalized.starts_with(r))
            || self
                .excluded_paths
                .iter()
                .any(|p| normalized.starts_with(p))
            || self
                .explicit_sources
                .iter()
                .any(|p| normalized.starts_with(p))
    }
}

pub(super) fn collect_parsed_roots(
    facts: &SwiftFactMap,
    complete_packages: &mut BTreeMap<PathBuf, PackageCoverage>,
    xcode_configured: &mut PackageCoverage,
    incomplete_roots: &mut Vec<PathBuf>,
) {
    for pkg in &facts.packages {
        let root = normalize_path(&pkg.package_root);
        match &pkg.xcode {
            None => {
                let incomplete = pkg.has_parse_error
                    || pkg
                        .targets
                        .values()
                        .any(|target| target.is_test && target.guessed_root)
                    || !pkg.manifest_gaps.is_empty();
                if incomplete {
                    incomplete_roots.push(root);
                } else {
                    complete_packages
                        .entry(root)
                        .or_default()
                        .extend_swiftpm_package(pkg);
                }
            }
            Some(origin) => {
                xcode_configured.extend_xcode_package(pkg);
                let pbx_diag = facts.xcode_diagnostics.iter().any(|diag| {
                    pkg.manifest_paths.iter().any(|manifest| {
                        manifest.file_name().is_some_and(|n| n == "project.pbxproj")
                            && normalize_path(&diag.path) == normalize_path(manifest)
                    })
                });
                if origin.has_unresolved_members || pbx_diag {
                    incomplete_roots.push(root);
                }
            }
        }
    }
    for coverage in complete_packages.values_mut() {
        coverage.dedup();
    }
    xcode_configured.dedup();
}

pub(super) fn collect_missing_configured_roots(
    repo_root: &Path,
    swift: &SwiftConfig,
    facts: &SwiftFactMap,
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
            incomplete_roots.push(pkg_root);
        }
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
