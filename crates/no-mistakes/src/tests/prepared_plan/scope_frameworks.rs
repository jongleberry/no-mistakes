use super::scope::SeedScopeRequest;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use crate::tests::configured_plan::compile_globset;
use crate::tests::TestFramework;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) fn collect_framework_scope(request: &SeedScopeRequest<'_>) -> Result<Vec<PathBuf>> {
    let SeedScopeRequest {
        root,
        args,
        config,
        discovery_files,
        prepared_test_projects,
        ..
    } = *request;
    let mut scoped = Vec::new();
    let include_selectors = matches!(args.framework, None | Some(TestFramework::Playwright));
    let active_playwright = include_selectors
        || (matches!(args.framework, Some(TestFramework::Vitest))
            && crate::playwright::integration_routes::configured(config));
    if active_playwright {
        super::scope_playwright::collect_playwright_scope(request, include_selectors, &mut scoped)?;
    }
    if matches!(args.framework, None | Some(TestFramework::Dotnet)) {
        collect_dotnet_scope(root, config, discovery_files, &mut scoped);
    }
    if matches!(args.framework, None | Some(TestFramework::Swift)) {
        extend_under_dirs(
            root,
            &config.tests.swift.packages,
            discovery_files,
            &mut scoped,
        );
        if let Some(facts) = prepared_test_projects.swift_facts() {
            let local_dirs: Vec<_> = facts
                .packages
                .iter()
                .map(|pkg| pkg.package_root.clone())
                .collect();
            extend_under_normalized_dirs(&local_dirs, discovery_files, &mut scoped);
        }
    }
    if matches!(args.framework, None | Some(TestFramework::Cargo)) {
        collect_cargo_scope(root, config, discovery_files, &mut scoped);
    }
    for (framework, dirs) in [
        (TestFramework::Python, &config.tests.python.packages),
        (TestFramework::Go, &config.tests.go.modules),
        (TestFramework::Rails, &config.tests.rails.apps),
        (TestFramework::Php, &config.tests.php.apps),
        (TestFramework::Java, &config.tests.java.packages),
        (TestFramework::Kotlin, &config.tests.kotlin.packages),
        (TestFramework::Elixir, &config.tests.elixir.apps),
        (TestFramework::Dart, &config.tests.dart.packages),
    ] {
        if args.framework.is_none() || args.framework == Some(framework) {
            extend_under_dirs(root, dirs, discovery_files, &mut scoped);
        }
    }
    if args.framework.is_none() {
        collect_check_command_entrypoints(root, config, discovery_files, &mut scoped)?;
    }
    Ok(scoped)
}

fn collect_check_command_entrypoints(
    root: &Path,
    config: &NoMistakesConfig,
    discovery_files: &[PathBuf],
    scoped: &mut Vec<PathBuf>,
) -> Result<()> {
    let mut entrypoints = Vec::new();
    for def in &config.checks.commands {
        if !def.always && !def.entrypoints.is_empty() {
            entrypoints.extend(
                def.entrypoints
                    .iter()
                    .map(|pattern| crate::codebase::glob_normalize::normalize(pattern)),
            );
        }
    }
    let Some(set) = compile_globset(&entrypoints)? else {
        return Ok(());
    };
    scoped.extend(
        discovery_files
            .iter()
            .filter(|path| set.is_match(relative_slash_path(root, path)))
            .cloned(),
    );
    Ok(())
}

fn collect_cargo_scope(
    root: &Path,
    config: &NoMistakesConfig,
    discovery_files: &[PathBuf],
    scoped: &mut Vec<PathBuf>,
) {
    extend_under_dirs(root, &config.tests.rust.packages, discovery_files, scoped);
    let dirs: Vec<PathBuf> = config
        .tests
        .rust
        .packages
        .iter()
        .map(|dir| normalize_path(&crate::config::resolve(root, Path::new(dir))))
        .collect();
    let normalized_root = normalize_path(root);
    for path in discovery_files {
        let name = path.file_name().and_then(|n| n.to_str());
        let is_cargo_meta = matches!(name, Some("Cargo.toml" | "Cargo.lock"))
            && path.parent().is_some_and(|parent| {
                parent.starts_with(&normalized_root)
                    && (parent == normalized_root || dirs.iter().any(|dir| dir.starts_with(parent)))
            });
        let is_fixture = path
            .strip_prefix(&normalized_root)
            .ok()
            .and_then(|rel| rel.components().next())
            .and_then(|comp| comp.as_os_str().to_str())
            .is_some_and(|dir| matches!(dir, "test-cases" | "fixtures"));
        if is_cargo_meta || (!dirs.is_empty() && is_fixture) {
            scoped.push(path.clone());
        }
    }
}

fn collect_dotnet_scope(
    root: &Path,
    config: &NoMistakesConfig,
    discovery_files: &[PathBuf],
    scoped: &mut Vec<PathBuf>,
) {
    let mut dirs = Vec::new();
    for entry in config
        .tests
        .dotnet
        .projects
        .values()
        .map(|project| &project.project)
        .chain(&config.tests.dotnet.solutions)
    {
        let abs = normalize_path(&crate::config::resolve(root, Path::new(entry)));
        let dir = if abs.extension().is_some() {
            abs.parent().unwrap_or(root).to_path_buf()
        } else {
            abs
        };
        dirs.push(dir);
    }
    extend_under_normalized_dirs(&dirs, discovery_files, scoped);
    let normalized_root = normalize_path(root);
    for path in discovery_files {
        if path.file_name().and_then(|n| n.to_str()) == Some("Directory.Packages.props")
            && path.parent().is_some_and(|parent| {
                parent.starts_with(&normalized_root)
                    && dirs.iter().any(|dir| dir.starts_with(parent))
            })
        {
            scoped.push(path.clone());
        }
    }
}

fn extend_under_dirs(
    root: &Path,
    dirs: &[String],
    discovery_files: &[PathBuf],
    scoped: &mut Vec<PathBuf>,
) {
    let normalized: Vec<PathBuf> = dirs
        .iter()
        .map(|dir| normalize_path(&crate::config::resolve(root, Path::new(dir))))
        .collect();
    extend_under_normalized_dirs(&normalized, discovery_files, scoped);
}

fn extend_under_normalized_dirs(
    dirs: &[PathBuf],
    discovery_files: &[PathBuf],
    scoped: &mut Vec<PathBuf>,
) {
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
