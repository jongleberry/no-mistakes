use crate::codebase::ts_source::{has_disable_file_comment, relative_slash_path};
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::Path;

mod ast;
mod execution;
pub(crate) mod native;
mod selection;
use selection::{check_items, CheckContext};
mod paths;
pub(crate) use paths::uses_csharp_projects;
use execution::{check_files, BorrowedFactItem};
pub(super) use paths::{compile_exclude_glob, normalize_exclude};

pub const RULE_ID: &str = "server-route-client-boundary";

pub(crate) use crate::codebase::ts_source::facts::react_analysis::ServerRouteClientBoundaryFacts as FileFacts;

pub(crate) fn extract_program(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> FileFacts {
    FileFacts {
        has_server_route_shape: ast::has_server_like_route_call_from_program(path, source, program),
        client_call_lines: ast::client_call_lines_from_program(source, program),
        disabled: has_disable_file_comment(source, RULE_ID),
        ..Default::default()
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    pub(super) excludes: Vec<String>,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files = crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    check_files(&root, config, &files)
}

pub(crate) fn diagnostics_with_facts_for_aggregate_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    sources: &crate::codebase::ts_source::SourceStore,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    defer_suppression: bool,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let (native_paths, owners) = native::configured_scope(&root, config, shared.files(), Some(sources));
    let mut facts = Vec::new();
    for path in shared.files() {
        let is_ts = crate::codebase::dependencies::extract::is_indexable(path);
        let is_native = !is_ts
            && native::is_native_boundary_ext(path)
            && native_paths.contains(&crate::codebase::ts_resolver::normalize_path(path));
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[cfg(test)]
mod tests_support;
