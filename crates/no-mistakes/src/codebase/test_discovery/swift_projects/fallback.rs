use super::super::DiscoveryRequest;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::ConfigProject;
use std::path::{Path, PathBuf};

/// Controls whether Swift filename fallback may run outside configured targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::test_discovery) enum SwiftFallbackScope {
    Unrestricted,
    IncompletePackages {
        incomplete_roots: Vec<PathBuf>,
        all_package_roots: Vec<PathBuf>,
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
            return Self::IncompletePackages {
                incomplete_roots: Vec::new(),
                all_package_roots: Vec::new(),
            };
        };
        let mut all_package_roots = Vec::new();
        let mut incomplete_roots = Vec::new();
        for pkg in facts.packages.iter().filter(|pkg| pkg.xcode.is_none()) {
            let root = normalize_path(&pkg.package_root);
            let incomplete = pkg
                .targets
                .values()
                .any(|target| target.is_test && target.guessed_root)
                || !pkg.manifest_gaps.is_empty();
            if incomplete {
                incomplete_roots.push(root.clone());
            }
            all_package_roots.push(root);
        }
        Self::IncompletePackages {
            incomplete_roots,
            all_package_roots,
        }
    }

    pub(in crate::codebase::test_discovery) fn is_authoritative(&self) -> bool {
        matches!(
            self,
            Self::IncompletePackages {
                incomplete_roots,
                ..
            } if incomplete_roots.is_empty()
        )
    }

    pub(in crate::codebase::test_discovery) fn allows_path(&self, path: &Path) -> bool {
        let Self::IncompletePackages {
            incomplete_roots,
            all_package_roots,
        } = self
        else {
            return true;
        };
        if incomplete_roots.is_empty() {
            return false;
        }
        let normalized = normalize_path(path);
        let owner = all_package_roots
            .iter()
            .filter(|root| normalized.starts_with(root.as_path()))
            .max_by_key(|root| root.components().count());
        owner.is_some_and(|root| incomplete_roots.contains(root))
    }
}

#[cfg(test)]
mod tests {
    use super::SwiftFallbackScope;
    use std::path::{Path, PathBuf};

    #[test]
    fn unrestricted_scope_allows_any_path() {
        let scope = SwiftFallbackScope::Unrestricted;
        assert!(!scope.is_authoritative());
        assert!(scope.allows_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")));
    }

    #[test]
    fn empty_incomplete_roots_are_authoritative_and_reject_paths() {
        let scope = SwiftFallbackScope::IncompletePackages {
            incomplete_roots: Vec::new(),
            all_package_roots: vec![PathBuf::from("/repo/packages/core")],
        };
        assert!(scope.is_authoritative());
        assert!(!scope.allows_path(Path::new("/repo/packages/core/Tests/CoreTests.swift")));
        assert!(!scope.allows_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")));
    }

    #[test]
    fn nested_complete_package_shields_files_from_incomplete_parent() {
        let scope = SwiftFallbackScope::IncompletePackages {
            incomplete_roots: vec![PathBuf::from("/repo/packages/dynamic")],
            all_package_roots: vec![
                PathBuf::from("/repo/packages/dynamic"),
                PathBuf::from("/repo/packages/dynamic/Nested"),
            ],
        };
        assert!(!scope.is_authoritative());
        assert!(scope.allows_path(Path::new(
            "/repo/packages/dynamic/Extra/Tests/DynTests.swift"
        )));
        assert!(!scope.allows_path(Path::new(
            "/repo/packages/dynamic/Nested/Extra/Tests/NestedTests.swift"
        )));
        assert!(!scope.allows_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")));
    }
}
