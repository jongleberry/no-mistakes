use super::{
    collect_project_seeds, PathSet, ProjectSeedScope, Result, SeedInventory, SeedScopeRequest,
    ServerRouteProjects, Warning,
};
use no_mistakes_core::codebase::test_discovery::omitted_test_matches;
use no_mistakes_core::codebase::ts_source::{checkout_warning, relative_slash_path};

pub(super) fn warn(request: &SeedScopeRequest<'_>, result: &mut SeedInventory) -> Result<()> {
    use super::TestFramework;
    let framework = request.args.framework;
    let mut count = request
        .sources
        .inventory()
        .omitted_package_sources(
            request.root,
            request.config,
            matches!(framework, None | Some(TestFramework::Python)),
            matches!(framework, None | Some(TestFramework::Cargo)),
        )
        .len();
    if super::super::javascript_dependency_framework(framework) {
        count += missing_javascript(request)?;
    }
    if count > 0 {
        result.inventory.skipped_files += count;
        result.warnings.push(Warning {
            r#type: "incomplete-checkout".into(),
            message: checkout_warning(count),
            file: ".".into(),
            line: None,
        });
    }
    Ok(())
}

fn missing_javascript(request: &SeedScopeRequest<'_>) -> Result<usize> {
    let missing = request
        .sources
        .inventory()
        .omitted_sources(request.root, &request.config.filesystem.skip_directories);
    if missing.is_empty() {
        return Ok(0);
    }
    let count = if request.config.projects.is_empty() {
        missing.len()
    } else {
        // Project plans seed both project files and runner tests outside them.
        // Never add a missing path to the actual graph or execution targets.
        let mut seeds = PathSet::default();
        collect_project_seeds(
            ProjectSeedScope {
                root: request.root,
                config: request.config,
                config_path: request.config_path,
                sources: request.sources,
                discovery_files: &missing,
            },
            &ServerRouteProjects::default(),
            None,
            &mut seeds,
            &mut Vec::new(),
        )?;
        let runner = request.args.framework.map(super::super::test_runner);
        let filters = request.prepared_test_projects.project_filters();
        missing
            .iter()
            .filter(|path| {
                if seeds.contains(*path) {
                    return true;
                }
                let rel = relative_slash_path(request.root, path);
                omitted_test_matches(&filters, runner, &rel)
            })
            .count()
    };
    Ok(count)
}
