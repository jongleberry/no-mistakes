mod project_sources;

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::test_discovery::{NamedProjects, Ownership, RunnerProjects, TestRunner};
use crate::codebase::ts_source::{relative_slash_path, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::VITEST_PROJECT_MAPPING as RULE_ID;
pub use no_mistakes_testing_engine::vitest_project_mapping::Options;
use project_sources::vitest_projects;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn check_with_files_and_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    catalog: Option<&super::PreparedVitestProjectCatalog>,
    snapshot: &VisiblePathSnapshot,
    facts: Option<&CheckFactMap>,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let standalone;
    let playwright = match config
        .runner_projects
        .get::<RunnerProjects>()
        .and_then(|projects| projects.playwright.as_deref())
    {
        Some(prepared) => prepared,
        None => {
            standalone =
                NamedProjects::from_snapshot(root, config, TestRunner::Playwright, snapshot);
            &standalone
        }
    };
    let findings =
        super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
            let opts: Options = rule.try_rule_options()?;
            let (mut files, target_roots) = super::selected_files::selected_rule_files_with_roots(
                root, config, rule, all_files,
            )?;
            if files.is_empty() {
                return Ok(Vec::new());
            }
            let projects: Vec<super::rule_set::MappedVitestProject> =
                vitest_projects(root, config, &opts, catalog)?
                    .into_iter()
                    .map(|project| super::rule_set::MappedVitestProject {
                        include: project.proven_include(),
                        name: project.policy_name.unwrap_or_else(|| "default".to_string()),
                        explicit: project.config.is_none(),
                        scope: project.scope,
                        unproven_include: project.unproven_include,
                        any_folder: project.any_folder,
                        exclude: project.exclude,
                    })
                    .collect();
            let candidate =
                no_mistakes_testing_engine::vitest_project_mapping::test_candidate(&opts);
            files.retain(|file| {
                let rel = relative_slash_path(root, file);
                candidate(&rel)
                    && !imports_playwright_test(facts, file)
                    && (!imports_value(facts, file, "bun:test", &["test", "it", "describe"])
                        || imports_vitest_test(facts, file)
                        || imports_value(facts, file, "vitest", &["*"]))
            });
            (super::rule_set::testing()
                .vitest_project_mapping
                .scan_projects)(root, &opts, &files, &target_roots, &projects)
        })?;
    // Uncertain ownership matters only if it can change an actual finding.
    let mut confirmed = Vec::new();
    for finding in findings {
        let path =
            no_mistakes_invocation::RepoPath::resolve_native_path(root, Path::new(&finding.file));
        // A test built from Vitest's own API cannot run under Playwright, so a
        // Playwright config, read or not, never explains its missing project.
        if imports_vitest_test(facts, &path) {
            confirmed.push(finding);
            continue;
        }
        match playwright.ownership(&path, &finding.file) {
            Ownership::Confirmed => {}
            Ownership::Excluded => confirmed.push(finding),
            Ownership::Possible => {
                // Return disabled findings to normal suppression accounting.
                let sources = snapshot.source_store_for(root);
                if sources
                    .suppressions_for_path(&path)
                    .and_then(|index| index.matching(RULE_ID, finding.line.try_into().ok(), true))
                    .is_some()
                {
                    confirmed.push(finding);
                    continue;
                }
                let message = "Cannot determine whether Playwright selects this file. Use static projects, testDir, testMatch and testIgnore settings.".to_string();
                if let Some(session) = session {
                    session.record_check_failure(CheckFailure {
                        consumer: RULE_ID.to_string(),
                        file: Some(path),
                        property: None,
                        message,
                    });
                } else {
                    return Err(CheckInputFailure {
                        file: Some(path),
                        property: None,
                        message,
                    }
                    .into());
                }
            }
        }
    }
    Ok(confirmed)
}

fn imports_playwright_test(facts: Option<&CheckFactMap>, file: &Path) -> bool {
    imports_value(facts, file, "@playwright/test", &["test", "default"])
}

fn imports_vitest_test(facts: Option<&CheckFactMap>, file: &Path) -> bool {
    imports_value(
        facts,
        file,
        "vitest",
        &["test", "it", "describe", "suite", "bench"],
    )
}

fn imports_value(
    facts: Option<&CheckFactMap>,
    file: &Path,
    module: &str,
    names: &[&str],
) -> bool {
    facts
        .and_then(|facts| facts.get_ts_facts(file))
        .is_some_and(|ts| {
            ts.imported_bindings.iter().any(|binding| {
                !binding.is_type_only
                    && binding.specifier == module
                    && names.contains(&binding.imported.as_str())
            })
        })
}
