//! Library entrypoint for `dynamodb` static analysis, runtime metrics budgets, and N-API parity bindings.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::rules::dynamodb_access_safety::{self as ddb, factories};
use crate::codebase::rules::path_filter::retain_scoped;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, relative_slash_path};
use anyhow::{bail, Result};
use no_mistakes_dynamodb_engine::budgets::evaluate_metrics_report;
use no_mistakes_dynamodb_engine::budgets::model::{
    DynamoMetricsInput, DynamoScenarioBudget, DynamodbAccessBudgetsOptions, DynamodbBudgetsReport,
};
use no_mistakes_dynamodb_engine::budgets::sanitize::parse_sanitized_metrics;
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

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamodbBudgetsApiOptions {
    pub root: Option<PathBuf>,
    pub metrics_paths: Vec<PathBuf>,
    pub metrics: Option<DynamoMetricsInput>,
    pub budget_config: Option<PathBuf>,
    pub budgets: Vec<DynamoScenarioBudget>,
    pub default_budget: Option<DynamoScenarioBudget>,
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
    files.retain(|path| ddb::is_dynamodb_source(path));
    let inventory = files.clone();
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
    let wrappers = ddb::normalized_wrappers(&options.custom_wrappers);
    let mut ts_scans: BTreeMap<PathBuf, Vec<Vec<String>>> = BTreeMap::new();
    let mut extracted = Vec::new();
    let mut rust_files = Vec::new();
    for path in files {
        let rel = relative_slash_path(&root, &path);
        let language = ddb::language(&path);
        let source = match sources.read_source_path(&path) {
            Ok(src) => src,
            Err(error) => {
                extracted.push(DynamoFileFacts {
                    file: rel,
                    language,
                    operations: Vec::new(),
                    unresolved_send_lines: Vec::new(),
                    parse_error: Some(format!("{error:#}")),
                });
                continue;
            }
        };
        if language.is_native_sdk() {
            let facts = sources.native_dynamo(language, &path, &rel, &source);
            if facts.has_evidence() {
                extracted.push(facts);
            }
        } else if language == DynamoLanguage::Rust {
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
        .filter(|facts| facts.has_evidence())
        .collect();
    extracted.extend(rust_extracted);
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
            if let Some(error) = fact_map.ts.get(&path).and_then(|f| f.parse_error.as_ref()) {
                extracted.push(DynamoFileFacts {
                    file: rel,
                    language: DynamoLanguage::TypeScript,
                    operations: Vec::new(),
                    unresolved_send_lines: Vec::new(),
                    parse_error: Some(error.clone()),
                });
            } else if let Some(scan) = factories::project(&fact_map, &path, &wrappers, &resolver) {
                if scan.has_evidence() {
                    extracted.push(scan);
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

/// Evaluate sanitized runtime/synthetic DynamoDB metrics against configured cost and contention budgets.
pub fn budgets(options: &DynamodbBudgetsApiOptions) -> Result<DynamodbBudgetsReport> {
    crate::invocation::check_timeout()?;
    let cwd = std::env::current_dir()?;
    let raw_root = options.root.as_deref().unwrap_or_else(|| Path::new("."));
    let root = normalize_path(&crate::cli::resolve_root(raw_root, &cwd));
    let session = AnalysisSession::new(crate::diagnostics::current());
    let _visible = session.visible_paths(&root);
    let sources = session
        .existing_sources_for(&root)
        .expect("discovered inventory owns sources");

    let mut eval_opts = if let Some(cfg_path) = &options.budget_config {
        let resolved = crate::config::resolve(&root, cfg_path);
        let raw = sources.read_source_path(&resolved)?;
        serde_yaml::from_str::<DynamodbAccessBudgetsOptions>(&raw)?
    } else {
        DynamodbAccessBudgetsOptions::default()
    };
    if !options.budgets.is_empty() {
        eval_opts.budgets = options.budgets.clone();
    }
    if let Some(id) = options.default_budget.as_ref() {
        eval_opts.default_budget = Some(id.clone());
    }
    if let Some(m) = options.metrics.as_ref() {
        eval_opts.metrics = Some(m.clone());
    }
    let metric_paths = if options.metrics_paths.is_empty() {
        eval_opts.metrics_paths.iter().map(PathBuf::from).collect()
    } else {
        options.metrics_paths.clone()
    };
    if metric_paths.is_empty() && eval_opts.metrics.is_none() {
        bail!("dynamodb budgets requires --metrics / metricsPaths or inline metrics");
    }
    let mut inputs = Vec::with_capacity(metric_paths.len());
    for p in metric_paths {
        let resolved = crate::config::resolve(&root, &p);
        let rel = relative_slash_path(&root, &resolved);
        let raw = sources.read_source_path(&resolved)?;
        inputs.push((rel, parse_sanitized_metrics(&resolved, &raw)?));
    }
    evaluate_metrics_report(&inputs, &eval_opts)
}
