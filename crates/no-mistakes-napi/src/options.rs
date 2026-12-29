use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result as AnyhowResult};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use no_mistakes::codebase::dependencies::RelationshipArg;
use no_mistakes::codebase::symbols::{ExportKindArg, Include, SymbolsMode};

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ProjectOptions {
    pub(crate) effort: Option<no_mistakes::config::v2::Effort>,
    pub(crate) only: Vec<String>,
    pub(crate) skip: Vec<String>,
    pub(crate) root: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) filters: Vec<String>,
    pub(crate) targets: Vec<String>,
    pub(crate) files: Vec<String>,
    pub(crate) roots: Vec<String>,
    pub(crate) depth: Option<usize>,
    pub(crate) assert_no_fetch: bool,
    pub(crate) timings: bool,
    pub(crate) include_suppressed: bool,
    pub(crate) include_runner_config_deadlines: bool,
    pub(crate) include_sql_verdicts: bool,
    pub(crate) allow_growth: bool,
    pub(crate) transfer: Option<String>,
    pub(crate) connection_env: Option<String>,
    pub(crate) catalog_conflicts: Option<no_mistakes::check_runner::CatalogConflicts>,
    pub(crate) catalog_conflict_treatment:
        Option<no_mistakes::check_runner::CatalogConflictTreatment>,
    /// Merge-base ref for shrink-only allow lists. Same as `check --base`.
    pub(crate) base: Option<String>,
    pub(crate) include_diagnostics: bool,
    pub(crate) direction: Option<String>,
    /// `react usages` target component (`path` or `path#Symbol`).
    pub(crate) target: Option<String>,
    /// `react usages` `--include` spec (comma-separated `stories,tests,props`).
    pub(crate) include: Option<String>,
}

include!("options_config_resolve.rs");

include!("options_flow_and_planning.rs");

include!("options_query.rs");

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FetchesOptions {
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) targets: Vec<String>,
}

include!("options_ci.rs");

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaywrightOptions {
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) playwright_config: Vec<String>,
    pub(crate) project: Option<String>,
    /// The `.no-mistakes.yml` `projects:` key of the frontend app to
    /// analyze. Only needed when the repository configures more than one
    /// `type: nextjs` project and `tests.playwright.apps.<project>.project`
    /// is not set.
    pub(crate) app: Option<String>,
    pub(crate) files: Vec<String>,
    pub(crate) assert_conditional_tests: bool,
    pub(crate) allow_skipped_tests: bool,
    pub(crate) assert_unique_test_ids: bool,
    pub(crate) assert_unique_html_ids: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TraverseOptions {
    pub(crate) files: Vec<EntrypointOption>,
    pub(crate) root: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) depth: Option<usize>,
    pub(crate) filters: Vec<String>,
    pub(crate) target_modules: Vec<String>,
    pub(crate) tests: Vec<String>,
    pub(crate) relationships: Vec<String>,
    pub(crate) include_symbols: bool,
    pub(crate) candidate_include: Vec<String>,
    pub(crate) candidate_exclude: Vec<String>,
    pub(crate) projection: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SymbolOptions {
    pub(crate) files: Vec<String>,
    pub(crate) root: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) mode: Option<String>,
    pub(crate) symbol: Option<String>,
    pub(crate) kinds: Vec<String>,
    pub(crate) include: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ImportUsagesOptions {
    pub(crate) files: Vec<String>,
    pub(crate) root: Option<String>,
    pub(crate) scan_roots: Vec<String>,
    pub(crate) filters: Vec<String>,
}

include!("options_entrypoint.rs");

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Tests exercise string options parsing.")
)]
pub(crate) fn parse_options<T: for<'de> Deserialize<'de>>(options_json: &str) -> napi::Result<T> {
    serde_json::from_str(options_json)
        .map_err(|error| napi::Error::from_reason(format!("invalid options JSON: {error}")))
}

pub(crate) fn parse_options_value<T: for<'de> Deserialize<'de>>(options: Value) -> napi::Result<T> {
    serde_json::from_value(options)
        .map_err(|error| napi::Error::from_reason(format!("invalid options JSON: {error}")))
}

include!("options_test_json.rs");

#[cfg(test)]
#[path = "options_test_json_tests.rs"]
mod options_test_json_tests;

/// The project root as one absolute path, however the caller spells it.
pub(crate) fn resolve_project_root(root: Option<&str>) -> AnyhowResult<PathBuf> {
    let root = Path::new(root.unwrap_or("."));
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        let cwd = std::env::current_dir().context("reading current directory")?;
        no_mistakes::cli::resolve_root(root, &cwd)
    };
    Ok(no_mistakes::codebase::ts_resolver::normalize_path(&root))
}

/// `roots` and `files` name one input of the queue and server functions.
pub(crate) fn project_roots(options: &ProjectOptions) -> Vec<String> {
    [options.roots.as_slice(), &options.files].concat()
}

/// `targets` and `files` name one input of the React functions.
pub(crate) fn react_targets(options: &ProjectOptions) -> Vec<String> {
    [options.targets.as_slice(), &options.files].concat()
}

pub(crate) fn parse_relationship(value: &str) -> AnyhowResult<RelationshipArg> {
    <RelationshipArg as clap::ValueEnum>::from_str(value, false)
        .map_err(|_| anyhow::anyhow!("unknown relationship: {value}"))
}

pub(crate) fn parse_export_kind(value: &str) -> AnyhowResult<ExportKindArg> {
    match value {
        "function" => Ok(ExportKindArg::Function),
        "class" => Ok(ExportKindArg::Class),
        "const" => Ok(ExportKindArg::Const),
        "let" => Ok(ExportKindArg::Let),
        "var" => Ok(ExportKindArg::Var),
        "type" => Ok(ExportKindArg::Type),
        "interface" => Ok(ExportKindArg::Interface),
        "enum" => Ok(ExportKindArg::Enum),
        "default" => Ok(ExportKindArg::Default),
        "re-export" => Ok(ExportKindArg::ReExport),
        "struct" => Ok(ExportKindArg::Struct),
        "module" => Ok(ExportKindArg::Module),
        "macro" => Ok(ExportKindArg::Macro),
        "property" => Ok(ExportKindArg::Property),
        "delegate" => Ok(ExportKindArg::Delegate),
        _ => bail!("unknown export kind: {value}"),
    }
}

pub(crate) fn parse_include(value: Option<&str>) -> AnyhowResult<Include> {
    match value.unwrap_or("exports") {
        "exports" => Ok(Include::Exports),
        "imports" => Ok(Include::Imports),
        "both" => Ok(Include::Both),
        value => bail!("unknown include value: {value}"),
    }
}

include!("options_symbols.rs");

include!("options_routing.rs");
