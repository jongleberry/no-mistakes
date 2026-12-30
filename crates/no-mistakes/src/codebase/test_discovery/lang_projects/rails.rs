use crate::integration_tests::project_config::prefix_globs;
use no_mistakes_testing_engine::vitest_project_merge::SuitePatterns;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// The Rails frontend also hosts standalone Minitest suites. Only Rails uses
// the suffix-only default glob, even when both suites share a repository.
pub(in crate::codebase::test_discovery) fn rails_roots(visible: &[PathBuf]) -> BTreeSet<PathBuf> {
    visible
        .iter()
        .filter(|path| {
            path.ends_with("bin/rails")
                || path.ends_with("config/application.rb")
                || path.ends_with("config/routes.rb")
        })
        .filter_map(|path| path.parent()?.parent())
        .map(crate::codebase::ts_resolver::normalize_path)
        .collect()
}

pub(super) fn prefix_suites(
    root: &Path,
    package_root: &Path,
    rails_roots: &BTreeSet<PathBuf>,
) -> Vec<SuitePatterns> {
    if package_root
        .ancestors()
        .any(|dir| rails_roots.contains(dir))
    {
        return Vec::new();
    }
    let prefix = ["**/test/**/test_*.rb".to_string()];
    let mut exclude = prefix_globs(
        root,
        package_root,
        &["**/test/**/test_helper.rb".to_string()],
    );
    for rails_root in rails_roots {
        if rails_root.starts_with(package_root) {
            exclude.extend(prefix_globs(root, rails_root, &prefix));
        }
    }
    vec![SuitePatterns {
        runs_by_default: false,
        runtime_include: None,
        unresolved: None,
        include: prefix_globs(root, package_root, &prefix),
        exclude,
    }]
}
