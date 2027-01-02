use anyhow::{bail, Result};
use no_mistakes_core::codebase::ts_source::{has_disable_file_comment, relative_slash_path};
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use serde::Deserialize;
use std::path::Path;

mod ast;
mod execution;
pub mod native;
mod selection;
use selection::{check_items, CheckContext};
mod paths;
use execution::{check_files, BorrowedFactItem};
pub use paths::uses_csharp_projects;
use paths::{compile_exclude_glob, normalize_exclude};

pub const RULE_ID: &str = "server-route-client-boundary";

pub(crate) use no_mistakes_core::codebase::ts_source::facts::react_analysis::ServerRouteClientBoundaryFacts as FileFacts;

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    for (index, pattern) in options.excludes.iter().enumerate() {
        compile_exclude_glob(normalize_exclude(pattern))
            .map_err(|error| invalid(&rule.rule, option("excludes").index(index), error))?;
    }
    Ok(())
}

pub fn extract_program(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> FileFacts {
    // The standalone check has no prepared semantic model.
    let built = (source.contains("fetch") || source.contains(r"\u"))
        .then(|| oxc_semantic::SemanticBuilder::new().build(program));
    let scope = built.as_ref().map(|built| {
        no_mistakes_core::codebase::ts_source::facts::react_analysis::BoundaryScope {
            scope: built.semantic.scoping(),
            loaders: &[],
            non_loaders: &[],
        }
    });
    extract_scoped_program(path, source, program, scope)
}

pub fn extract_scoped_program(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    scope: Option<no_mistakes_core::codebase::ts_source::facts::react_analysis::BoundaryScope<'_>>,
) -> FileFacts {
    FileFacts {
        has_server_route_shape: ast::has_server_like_route_call_from_program(path, source, program),
        disabled: has_disable_file_comment(source, RULE_ID),
        ..ast::client_call_lines_from_program(source, program, scope)
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(super) excludes: Vec<String>,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let files = no_mistakes_core::codebase::ts_source::discover_files(
        &root,
        &config.filesystem.skip_directories,
    );
    check_files(&root, config, &files)
}

pub fn diagnostics_with_facts_for_aggregate_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let (native_paths, owners) =
        native::configured_scope(&root, config, shared.files(), Some(sources));
    let mut facts = Vec::new();
    for path in shared.files() {
        let is_ts = no_mistakes_core::codebase::dependencies::extract::is_indexable(path);
        let is_native = !is_ts
            && native::is_native_boundary_ext(path)
            && native_paths.contains(&no_mistakes_core::codebase::ts_resolver::normalize_path(
                path,
            ));
        if !is_ts && !is_native {
            continue;
        }
        let Some(file) = shared.ts.get(path) else {
            continue;
        };
        let Some(boundary) = file.server_route_client_boundary.as_ref() else {
            bail!("{} requires boundary facts for {}", RULE_ID, path.display());
        };
        let parse_error = if is_native {
            file.server_route_client_boundary_error.as_deref()
        } else {
            file.parse_error.as_deref()
        };
        facts.push(BorrowedFactItem::new(
            path.as_path(),
            boundary,
            file.ts.operational_error.as_deref().or(parse_error),
        ));
    }
    check_items(
        CheckContext {
            owners: &owners,
            session,
            root: &root,
            config,
            sources,
            inferred_roots,
            defer_suppression,
        },
        &facts,
        |item| item.path,
        |item| (item.facts, item.error),
    )
}

fn client_findings_for_file(root: &Path, path: &Path, facts: &FileFacts) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    facts
        .client_call_lines
        .iter()
        .copied()
        .map(|line| RuleFinding { causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line,
            message: "client HTTP call is in a server route folder; move request clients out of route definition folders or narrow server route globs so AST route extraction stays unambiguous".to_string(),
            import: None,
            target: None, uncovered_lines: Vec::new()
        })
        .collect()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_support;
