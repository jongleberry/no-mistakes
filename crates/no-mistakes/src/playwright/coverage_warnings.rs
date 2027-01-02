use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::codebase::test_discovery::DiscoveredTests;
use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::codebase::ts_source::is_test_file;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use crate::fetch::types::SkippedHttpHelperReason;
use crate::fx::{FxHashMap, PathSet};
use crate::playwright::coverage_warnings_scope::ServerWarningProjects;
use crate::playwright::selectors;
use crate::tests::plan::relative_path;
use crate::tests::Warning;
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn for_plan(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    changed_files: &[PathBuf],
    discovered: &DiscoveredTests,
    test_filter: &TestFileFilter,
    route_closures: Option<&FxHashMap<String, PathSet>>,
) -> Result<Vec<Warning>> {
    let mut warnings: Vec<_> = graph
        .playwright_navigations()
        .config_warnings
        .iter()
        .map(|(path, message)| Warning {
            r#type: if no_mistakes_playwright::sveltekit::is_config_file(path) {
                "playwright-sveltekit-config-unreadable"
            } else {
                "playwright-next-config-unreadable"
            }
            .into(),
            message: message.clone(),
            file: relative_path(root, path),
            line: None,
        })
        .collect();
    let server_projects = ServerWarningProjects::new(root, config)?;
    let discovered_specs: HashSet<&Path> = discovered.tests.iter().map(PathBuf::as_path).collect();
    let backend_changes: Vec<_> = changed_files
        .iter()
        .filter(|path| {
            server_projects.includes_change(path, route_closures)
                && is_runtime_backend_source(root, path, test_filter, &discovered_specs)
        })
        .collect();
    let skipped_helpers = graph.skipped_http_helpers();
    if !backend_changes.is_empty() || !skipped_helpers.is_empty() {
        let specs: Vec<_> = discovered.tests.iter().map(NodeId::file).collect();
        let mut reachable = graph.barrel_aware_reachable_files(&specs);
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
            reachable.extend(changed_files.iter().cloned());
            for (path, calls) in skipped_helpers {
                if reachable.contains(path.as_path()) {
                    let file = relative_path(root, path);
                    warnings.extend(
                        calls
                            .iter()
                            .map(|call| skipped_helper_warning(&file, call.line, &call.reason)),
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
    warnings.extend(
        graph
            .browser_setting_warnings()
            .iter()
            .map(|warning| Warning {
                r#type: "playwright-browser-setting-unreadable".into(),
                message: warning.plan_message(),
                file: relative_path(root, &warning.config_file),
                line: Some(warning.config_line),
            }),
    );
    Ok(warnings)
}

fn skipped_helper_warning(file: &str, line: usize, reason: &SkippedHttpHelperReason) -> Warning {
    let reason = match reason {
        SkippedHttpHelperReason::PlaywrightRequest(detail) => return Warning {
            r#type: "playwright-backend-unreachable".into(),
            message: detail.as_deref().unwrap_or(
                "Cannot link this Playwright request to a backend route. Pass a static root-relative path.",
            ).into(),
            file: file.to_owned(),
            line: Some(line as u32),
        },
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

pub(super) fn is_runtime_backend_source(
    root: &Path,
    path: &Path,
    test_filter: &TestFileFilter,
    discovered_specs: &HashSet<&Path>,
) -> bool {
    if !path.is_file() || !selectors::is_source_file(path) || discovered_specs.contains(path) {
        return false;
    }
    let rel = relative_path(root, path);
    let mut parts = rel.split('/');
    let basename = parts.next_back().unwrap_or("");
    let lower_name = basename.to_ascii_lowercase();
    if lower_name.ends_with(".d.ts")
        || lower_name.ends_with(".d.mts")
        || lower_name.ends_with(".d.cts")
    {
        return false;
    }
    if test_filter.is_match_rel(&rel) || is_test_file(&rel) {
        return false;
    }
    if parts.any(is_test_helper_dir) {
        return false;
    }
    !(lower_name.starts_with("vitest.setup.")
        || lower_name.starts_with("jest.setup.")
        || lower_name.starts_with("vitest.config.")
        || lower_name.starts_with("jest.config.")
        || lower_name.starts_with("playwright.config."))
}

fn is_test_helper_dir(segment: &str) -> bool {
    segment.eq_ignore_ascii_case("test-helpers")
        || segment.eq_ignore_ascii_case("test_helpers")
        || segment.eq_ignore_ascii_case("test-utils")
        || segment.eq_ignore_ascii_case("test_utils")
        || segment.eq_ignore_ascii_case("__tests__")
        || segment.eq_ignore_ascii_case("__mocks__")
        || segment.eq_ignore_ascii_case("__fixtures__")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "coverage_warnings_tests.rs"]
mod tests;
