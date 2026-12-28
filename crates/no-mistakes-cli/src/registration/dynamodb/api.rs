//! Library entrypoint for `dynamodb` static analysis, runtime metrics budgets, and N-API parity bindings.

mod budgets;
pub use budgets::{budgets, DynamodbBudgetsApiOptions};

use super::safety::{self as ddb, factories};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::path_filter::retain_scoped;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{
    discover_files_from_visible, relative_slash_path, SourceStore,
};
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoLanguage};
use no_mistakes_dynamodb_engine::ts::has_ts_dynamodb_hint;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamodbAnalyzeOptions {
    pub root: Option<PathBuf>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub custom_wrappers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamodbAnalyzeReport {
    pub files: Vec<DynamoFileFacts>,
    pub operations_count: usize,
}

pub(super) type OpenedRoot = (PathBuf, Arc<AnalysisSession>, Arc<SourceStore>);

pub(super) fn open_root(raw: Option<&Path>) -> Result<OpenedRoot> {
    let cwd = std::env::current_dir()?;
    let root = normalize_path(&no_mistakes_core::cli::resolve_root(
        raw.unwrap_or(Path::new(".")),
        &cwd,
    ));
    let session = AnalysisSession::new(no_mistakes_core::diagnostics::current());
    session.prepare_source_config(&root, None)?;
    let sources = session
        .existing_sources_for(&root)
        .expect("discovered inventory owns sources");
    Ok((root, session, sources))
}

/// Discover and extract normalized DynamoDB SDK operations once via prepared `CheckFactMap` and `AnalysisSession`.
pub fn analyze(options: &DynamodbAnalyzeOptions) -> Result<DynamodbAnalyzeReport> {
    no_mistakes_core::invocation::check_timeout()?;
    let (root, session, sources) = open_root(options.root.as_deref())?;
    let root_visible = session.visible_paths(&root).paths_for(&root);
    let mut files = discover_files_from_visible(&root, &[], &root_visible);
    files.retain(|path| ddb::is_dynamodb_source(path));
    let inventory = files.clone();
    retain_scoped(
        &root,
        "dynamodb-analyze",
        &options.include,
        &options.exclude,
        &mut files,
    )?;
    let wrappers = ddb::normalized_wrappers(&options.custom_wrappers);
    let mut ts_scans: BTreeMap<PathBuf, Vec<Vec<String>>> = BTreeMap::new();
    let (mut extracted, mut rust_files) = (Vec::new(), Vec::new());
    for path in files {
        let (rel, language) = (relative_slash_path(&root, &path), ddb::language(&path));
        let source = match sources.read_source_path(&path) {
            Ok(src) => src,
            Err(err) => {
                extracted.push(error_facts(rel, language, format!("{err:#}")));
                continue;
            }
        };
        match language {
            DynamoLanguage::Go => {
                let tree = sources.go_tree(&path, &source);
                let facts = no_mistakes_dynamodb_engine::go::extract(
                    &rel,
                    &source,
                    tree.as_ref().map(tree_sitter::Tree::root_node),
                );
                extracted.extend(Some(facts).filter(DynamoFileFacts::has_evidence));
            }
            lang if lang.is_native_sdk() => {
                let facts = sources.cached_native_dynamo(&path, || {
                    no_mistakes_dynamodb_engine::native::extract(lang, &rel, &source)
                });
                if facts.has_evidence() {
                    extracted.push((*facts).clone());
                }
            }
            DynamoLanguage::Python => {
                let module = sources.python_module(&path, &source).ok();
                let facts =
                    no_mistakes_dynamodb_engine::python::extract(&rel, &source, module.as_deref());
                extracted.extend(Some(facts).filter(DynamoFileFacts::has_evidence));
            }
            DynamoLanguage::Rust => rust_files.push((rel, source)),
            DynamoLanguage::TypeScript if has_ts_dynamodb_hint(&source, &wrappers) => {
                ts_scans.insert(path, vec![wrappers.clone()]);
            }
            _ => {}
        }
    }
    extracted.par_extend(
        rust_files
            .into_par_iter()
            .map(|(rel, src)| {
                no_mistakes_dynamodb_engine::rust::extract_rust_file_facts(&rel, &src, &wrappers)
            })
            .filter(DynamoFileFacts::has_evidence),
    );
    if !ts_scans.is_empty() {
        let ts_files: Vec<PathBuf> = ts_scans.keys().cloned().collect();
        factories::include_providers(&inventory, &sources, &wrappers, &mut ts_scans);
        let prepared = ts_scans.keys().cloned().collect();
        let plan = CheckFactPlan {
            dynamodb_access_safety_scans: Arc::new(ts_scans),
            ..Default::default()
        };
        let fact_map = collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &root,
            (prepared, Vec::new()),
            plan,
            None,
            sources,
        );
        let resolver = factories::resolver(&inventory, Some(&session));
        for path in ts_files {
            let rel = relative_slash_path(&root, &path);
            if let Some(err) = fact_map.ts.get(&path).and_then(|f| f.parse_error.as_ref()) {
                extracted.push(error_facts(rel, DynamoLanguage::TypeScript, err.clone()));
            } else if let Some(scan) =
                factories::project(&root, &fact_map, &path, &wrappers, &resolver)
            {
                extracted.extend(Some(scan).filter(DynamoFileFacts::has_evidence));
            }
        }
    }
    extracted.sort_by(|a, b| a.file.cmp(&b.file));
    let operations_count = extracted.iter().map(|f| f.operations.len()).sum();
    no_mistakes_core::invocation::check_timeout()?;
    Ok(DynamodbAnalyzeReport {
        files: extracted,
        operations_count,
    })
}

fn error_facts(file: String, language: DynamoLanguage, error: String) -> DynamoFileFacts {
    DynamoFileFacts {
        file,
        language,
        operations: Vec::new(),
        unresolved_send_lines: Vec::new(),
        parse_error: Some(error),
    }
}
