//! Library entrypoint for `dynamodb` static analysis and N-API parity bindings.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::dynamodb_access_safety::is_dynamodb_source;
use crate::codebase::rules::path_filter::retain_scoped;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, relative_slash_path};
use anyhow::Result;
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::facts::DynamoFileFacts;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

/// Discover and extract normalized DynamoDB SDK operations once via `AnalysisSession` / `SourceStore`.
pub fn analyze(options: &DynamodbAnalyzeOptions) -> Result<DynamodbAnalyzeReport> {
    crate::invocation::check_timeout()?;
    let cwd = std::env::current_dir()?;
    let raw_root = options.root.as_deref().unwrap_or_else(|| Path::new("."));
    let root = normalize_path(&crate::cli::resolve_root(raw_root, &cwd));
    let session = AnalysisSession::new(crate::diagnostics::current());
    let visible = session.visible_paths(&root);
    let root_visible = visible.paths_for(&root);
    let mut files = discover_files_from_visible(&root, &[], &root_visible);
    files.retain(|path| is_dynamodb_source(path));
    retain_scoped(
        &root,
        "dynamodb-analyze",
        &options.include,
        &options.exclude,
        &mut files,
    )?;
    let sources = session
        .existing_sources_for(&root)
        .expect("discovered inventory owns sources");

    let mut extracted: Vec<DynamoFileFacts> = files
        .into_par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(&root, &path);
            let source = match sources.read_source_path(&path) {
                Ok(src) => src,
                Err(error) => {
                    return Some(DynamoFileFacts {
                        file: rel,
                        language: if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                            no_mistakes_dynamodb_engine::facts::DynamoLanguage::Rust
                        } else {
                            no_mistakes_dynamodb_engine::facts::DynamoLanguage::TypeScript
                        },
                        operations: Vec::new(),
                        parse_error: Some(format!("{error:#}")),
                    });
                }
            };
            let facts = extract_file_facts(&path, &rel, &source, &options.custom_wrappers)?;
            (!facts.operations.is_empty() || facts.parse_error.is_some()).then_some(facts)
        })
        .collect();
    extracted.sort_by(|a, b| a.file.cmp(&b.file));
    let operations_count = extracted.iter().map(|f| f.operations.len()).sum();
    crate::invocation::check_timeout()?;
    Ok(DynamodbAnalyzeReport {
        files: extracted,
        operations_count,
    })
}
