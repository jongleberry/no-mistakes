//! Library entrypoint for `dynamodb` static analysis and N-API parity bindings.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::rules::dynamodb_access_safety::is_dynamodb_source;
use crate::codebase::rules::path_filter::retain_scoped;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, relative_slash_path};
use anyhow::Result;
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoLanguage};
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

/// Discover and extract normalized DynamoDB SDK operations once via prepared `CheckFactMap` and `AnalysisSession`.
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

    let mut wrappers = options.custom_wrappers.clone();
    wrappers.sort();
    wrappers.dedup();

    let mut ts_scans: BTreeMap<PathBuf, Vec<Vec<String>>> = BTreeMap::new();
    let mut extracted = Vec::new();
    let mut rust_files = Vec::new();
    for path in files {
        let rel = relative_slash_path(&root, &path);
        let is_rs = path.extension().and_then(|e| e.to_str()) == Some("rs");
        let source = match sources.read_source_path(&path) {
            Ok(src) => src,
            Err(error) => {
                extracted.push(DynamoFileFacts {
                    file: rel,
                    language: if is_rs {
                        DynamoLanguage::Rust
                    } else {
                        DynamoLanguage::TypeScript
                    },
                    operations: Vec::new(),
                    parse_error: Some(format!("{error:#}")),
                });
                continue;
            }
        };
        if is_rs {
            rust_files.push((rel, source));
        } else if no_mistakes_dynamodb_engine::ts::has_ts_dynamodb_hint(&source, &wrappers) {
            ts_scans.insert(path, vec![wrappers.clone()]);
        }
    }

    let rust_extracted: Vec<DynamoFileFacts> = rust_files
        .into_par_iter()
        .map(|(rel, source)| {
            no_mistakes_dynamodb_engine::rust::extract_rust_file_facts(&rel, &source, &wrappers)
        })
        .filter(|facts| !facts.operations.is_empty() || facts.parse_error.is_some())
        .collect();
    extracted.extend(rust_extracted);

    if !ts_scans.is_empty() {
        let ts_files: Vec<PathBuf> = ts_scans.keys().cloned().collect();
        let plan = CheckFactPlan {
            dynamodb_access_safety_scans: Arc::new(ts_scans),
            ..Default::default()
        };
        let fact_map = collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &root,
            (ts_files.clone(), Vec::new()),
            plan,
            None,
            sources,
        );
        for path in ts_files {
            let rel = relative_slash_path(&root, &path);
            if let Some(file_facts) = fact_map.ts.get(&path) {
                if let Some(parse_error) = &file_facts.parse_error {
                    extracted.push(DynamoFileFacts {
                        file: rel,
                        language: DynamoLanguage::TypeScript,
                        operations: Vec::new(),
                        parse_error: Some(parse_error.clone()),
                    });
                } else if let Some((_, ts_facts)) = file_facts.dynamodb_access_safety.first() {
                    if !ts_facts.operations.is_empty() || ts_facts.parse_error.is_some() {
                        extracted.push(ts_facts.clone());
                    }
                }
            }
        }
    }

    extracted.sort_by(|a, b| a.file.cmp(&b.file));
    let operations_count = extracted.iter().map(|f| f.operations.len()).sum();
    crate::invocation::check_timeout()?;
    Ok(DynamodbAnalyzeReport {
        files: extracted,
        operations_count,
    })
}
