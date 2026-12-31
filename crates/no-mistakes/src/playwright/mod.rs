pub mod analysis;
mod ast;
mod cli;
pub mod config;
pub(crate) mod coverage_warnings;
pub(crate) mod coverage_warnings_scope;
pub mod fsutil;
pub mod graph;
mod inputs;
pub mod integration_routes;
pub mod matcher;
pub(crate) mod navigation_warnings;
pub(crate) mod plan_warnings;
pub mod playwright_config;
pub mod test_calls;
pub use test_calls as playwright_tests;
pub mod playwright_urls;
pub mod prepared_facts;
mod routes;
mod rule_findings;
pub mod rules;
pub mod selectors;
pub(crate) mod sveltekit;
pub(crate) mod test_flow;
pub(crate) use crate::codebase::playwright_facts::test_file_occurrences;
#[cfg(test)]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
pub mod url;

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub use analysis::cli_run::run;
pub use cli::PlaywrightArgs;
pub use inputs::validate_files;

#[derive(Clone, Copy)]
pub enum PlaywrightReportKind {
    Check,
    Edges,
    Related,
    Tests,
}

pub struct PlaywrightReportOptions {
    pub root: PathBuf,
    pub config: Option<PathBuf>,
    pub playwright_config: Vec<PathBuf>,
    pub project: Option<String>,
    /// The `.no-mistakes.yml` `projects:` key of the frontend app to analyze.
    /// Only needed when the repository configures more than one
    /// `type: nextjs` project and `tests.playwright.apps.<project>.project`
    /// is not set; otherwise leave unset.
    pub app: Option<String>,
    pub files: Vec<PathBuf>,
    pub assert_conditional_tests: bool,
    pub allow_skipped_tests: bool,
    pub assert_unique_test_ids: bool,
    pub assert_unique_html_ids: bool,
}

pub fn report_json(kind: PlaywrightReportKind, options: PlaywrightReportOptions) -> Result<String> {
    crate::ast::with_request_parse_cache(|| report_json_with_cache(kind, options))
}

fn report_json_with_cache(
    kind: PlaywrightReportKind,
    options: PlaywrightReportOptions,
) -> Result<String> {
    let root = fsutil::absolutize(&options.root).context("failed to resolve root")?;
    if matches!(kind, PlaywrightReportKind::Related) {
        require_files(&options.files)?;
    }
    if matches!(
        kind,
        PlaywrightReportKind::Related | PlaywrightReportKind::Tests
    ) {
        validate_files(&root, &options.files)?;
    }
    let config_path = options.config.as_deref();
    let configs = &options.playwright_config;
    let project = options.project.clone();
    let app = options.app.clone();
    let snapshot = fsutil::VisiblePathSnapshot::new(&root);
    let settings = report_settings(&root, config_path, configs, project, app, &snapshot)?;
    let analysis = analysis::pipeline::analyze_with_policy_from_snapshot(
        &root,
        &settings,
        playwright_tests::TestPolicy {
            assert_conditional_tests: options.assert_conditional_tests,
            allow_skipped_tests: options.allow_skipped_tests,
        },
        analysis::types::UniqueSelectorPolicy {
            test_ids: options.assert_unique_test_ids,
            html_ids: options.assert_unique_html_ids,
            aggregate: false,
            configured_html_id_selector: false,
            literal_test_ids_only: false,
            literal_html_ids_only: false,
        },
        options.app.is_some(),
        &snapshot,
    );
    let analysis = analysis?;
    crate::ast::clear_request_parse_cache();

    match kind {
        PlaywrightReportKind::Check => to_pretty_json(&analysis.named(&analysis.coverage)),
        PlaywrightReportKind::Edges => to_pretty_json(&analysis.named(&analysis.edges)),
        PlaywrightReportKind::Related => {
            let related = analysis::output::build_related_report(
                &root,
                analysis.edges.candidates(),
                &options.files,
            );
            to_pretty_json(&analysis.named(&related))
        }
        PlaywrightReportKind::Tests => {
            let report = analysis::test_report::build_tests_report(
                analysis.edges.candidates(),
                &options.files,
                &root,
            );
            to_pretty_json(&analysis.named(&report))
        }
    }
}

pub fn report_settings(
    root: &Path,
    config_path: Option<&std::path::Path>,
    playwright_configs: &[PathBuf],
    project: Option<String>,
    app: Option<String>,
    snapshot: &fsutil::VisiblePathSnapshot,
) -> Result<config::Settings> {
    config::load_settings_from_visible(
        root,
        config_path,
        playwright_configs,
        project,
        app,
        snapshot,
    )
}

fn require_files(files: &[PathBuf]) -> Result<()> {
    if files.is_empty() {
        anyhow::bail!("files must contain at least one file");
    }
    Ok(())
}

fn to_pretty_json<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(Into::into)
}
