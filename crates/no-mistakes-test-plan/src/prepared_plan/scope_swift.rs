use no_mistakes_core::codebase::test_discovery::PreparedTestProjects;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) fn collect_swift_scope(
    root: &Path,
    config: &NoMistakesConfig,
    discovery_files: &[PathBuf],
    prepared_test_projects: &PreparedTestProjects,
    scoped: &mut Vec<PathBuf>,
) {
    let mut dirs: Vec<PathBuf> = config
        .tests
        .swift
        .packages
        .iter()
        .map(|dir| normalize_path(&no_mistakes_core::config::resolve(root, Path::new(dir))))
        .collect();
    let xcode = &config.tests.swift.xcode;
    dirs.extend(
        xcode
            .projects
            .iter()
            .chain(&xcode.workspaces)
            .map(|c| c.path.as_str())
            .chain(xcode.test_plans.iter().map(String::as_str))
            .map(|entry| {
                normalize_path(&no_mistakes_core::config::resolve(root, Path::new(entry)))
                    .parent()
                    .unwrap_or(root)
                    .to_path_buf()
            }),
    );
    if let Some(facts) = prepared_test_projects.swift_facts() {
        dirs.extend(facts.packages.iter().map(|pkg| pkg.package_root.clone()));
    }
    if dirs.is_empty() {
        return;
    }
    scoped.extend(
        discovery_files
            .iter()
            .filter(|path| dirs.iter().any(|dir| path.starts_with(dir)))
            .cloned(),
    );
}
