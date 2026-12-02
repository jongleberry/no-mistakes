use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::codebase::test_discovery::DiscoveredTests;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use crate::fetch::types::SkippedHttpHelperReason;
use crate::tests::plan::relative_path;
use crate::tests::Warning;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn for_plan(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    changed_files: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let server_roots: Vec<_> = config
        .projects
        .values()
        .filter(|project| project.type_ == Some(ProjectType::Server))
        .map(|project| normalize_path(&root.join(project.root.as_deref().unwrap_or("."))))
        .collect();
    let backend_changes: Vec<_> = changed_files
        .iter()
        .filter(|path| server_roots.iter().any(|scope| path.starts_with(scope)))
        .collect();
    let skipped_helpers = graph.skipped_http_helpers();
    if !backend_changes.is_empty() || !skipped_helpers.is_empty() {
        let specs: Vec<_> = discovered.tests.iter().map(NodeId::file).collect();
        let deps = graph.deps_of(&specs, None, None);
        let mut reachable: HashSet<_> = specs
            .iter()
            .chain(deps.iter().map(|entry| &entry.node))
            .filter_map(NodeId::as_file)
            .collect();
        for path in backend_changes {
            if !reachable.contains(path.as_path()) {
                let file = relative_path(root, path);
                warnings.push(Warning {
                    r#type: "playwright-backend-unreachable".into(),
                    message: format!("Backend change `{file}` has no path to a discovered Playwright spec. Check the server routes, HTTP client helpers, and page navigation configuration."),
                    file,
                    line: None,
                });
            }
        }
        if !skipped_helpers.is_empty() {
            reachable.extend(changed_files.iter().map(PathBuf::as_path));
            for (path, calls) in skipped_helpers {
                if reachable.contains(path.as_path()) {
                    let file = relative_path(root, path);
                    warnings.extend(
                        calls
                            .iter()
                            .map(|call| skipped_helper_warning(&file, call.line, call.reason)),
                    );
                }
            }
        }
    }
    if has_unbound_apps(config, discovered) {
        warnings.push(Warning {
            r#type: "playwright-app-binding-ambiguous".into(),
            message: "Multiple Next.js apps are configured and a Playwright project has no app binding. Set tests.playwright.apps.<playwright-project>.project to identify the app.".into(),
            file: config.loaded_config_path.relative_to(root).unwrap_or_default(),
            line: None,
        });
    }
    warnings
}

fn skipped_helper_warning(file: &str, line: usize, reason: SkippedHttpHelperReason) -> Warning {
    let reason = match reason {
        SkippedHttpHelperReason::DynamicUrl => "the URL is dynamic",
        SkippedHttpHelperReason::UnsupportedUrl => "the URL argument is missing or unsupported",
        SkippedHttpHelperReason::SpreadBeforeUrl => "a spread precedes the configured URL argument",
        SkippedHttpHelperReason::NonRootRelativeUrl => "the URL is not root-relative",
    };
    Warning {
        r#type: "playwright-http-helper-skipped".into(),
        message: format!(
            "Cannot link the configured HTTP helper call to a backend route because {reason}. Pass a static, root-relative URL at the configured argument position."
        ),
        file: file.to_owned(),
        line: Some(u32::try_from(line).unwrap_or(u32::MAX)),
    }
}

fn has_unbound_apps(config: &NoMistakesConfig, discovered: &DiscoveredTests) -> bool {
    let playwright = &config.tests.playwright;
    playwright.frontend_root.is_none()
        && config
            .projects
            .values()
            .filter(|project| project.type_ == Some(ProjectType::Nextjs))
            .take(2)
            .count()
            > 1
        && discovered.targets_by_path.values().flatten().any(|target| {
            target
                .project
                .as_ref()
                .and_then(|project| playwright.apps.get(project))
                .is_none_or(|binding| binding.project.is_none() && binding.frontend_root.is_none())
        })
}
