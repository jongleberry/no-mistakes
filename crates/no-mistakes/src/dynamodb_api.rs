//! Library entrypoint for `dynamodb` static analysis, runtime metrics budgets, and N-API parity bindings.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use crate::codebase::rules::dynamodb_access_safety::{self as ddb, factories};
use crate::codebase::rules::path_filter::retain_scoped;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, relative_slash_path, SourceStore};
use anyhow::{bail, Result};
use no_mistakes_dynamodb_engine::budgets::evaluate_metrics_report;
use no_mistakes_dynamodb_engine::budgets::model::{
    DynamoMetricsInput, DynamoScenarioBudget, DynamodbAccessBudgetsOptions, DynamodbBudgetsReport,
};
use no_mistakes_dynamodb_engine::budgets::sanitize::parse_sanitized_metrics;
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

type OpenedRoot = (PathBuf, Arc<AnalysisSession>, Arc<SourceStore>);

fn open_root(raw: Option<&Path>) -> Result<OpenedRoot> {
    let cwd = std::env::current_dir()?;
    let root = normalize_path(&crate::cli::resolve_root(
        raw.unwrap_or(Path::new(".")),
        &cwd,
    ));
    let session = AnalysisSession::new(crate::diagnostics::current());
    let _ = session.visible_paths(&root);
    let sources = session
        .existing_sources_for(&root)
        .expect("discovered inventory owns sources");
    Ok((root, session, sources))
}

/// Discover and extract normalized DynamoDB SDK operations once via prepared `CheckFactMap` and `AnalysisSession`.
pub fn analyze(options: &DynamodbAnalyzeOptions) -> Result<DynamodbAnalyzeReport> {
    crate::invocation::check_timeout()?;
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
            DynamoLanguage::Go => extracted.extend(
                Some(sources.go_dynamo(&path, &rel, &source)).filter(DynamoFileFacts::has_evidence),
            ),
            DynamoLanguage::Python => extracted.extend(
                Some(sources.python_dynamo(&path, &rel, &source))
                    .filter(DynamoFileFacts::has_evidence),
            ),
            DynamoLanguage::Rust => rust_files.push((rel, source)),
            DynamoLanguage::TypeScript if has_ts_dynamodb_hint(&source, &wrappers) => {
                ts_scans.insert(path, vec![wrappers.clone()]);
            }
            DynamoLanguage::TypeScript => {}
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
            } else if let Some(scan) = factories::project(&fact_map, &path, &wrappers, &resolver) {
                extracted.extend(Some(scan).filter(DynamoFileFacts::has_evidence));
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

fn error_facts(file: String, language: DynamoLanguage, error: String) -> DynamoFileFacts {
    DynamoFileFacts {
        file,
        language,
        operations: Vec::new(),
        unresolved_send_lines: Vec::new(),
        parse_error: Some(error),
    }
}

/// Evaluate sanitized runtime/synthetic DynamoDB metrics against configured cost and contention budgets.
pub fn budgets(options: &DynamodbBudgetsApiOptions) -> Result<DynamodbBudgetsReport> {
    crate::invocation::check_timeout()?;
    let (root, _session, sources) = open_root(options.root.as_deref())?;
    let mut eval_opts = match &options.budget_config {
        Some(cfg) => {
            serde_yaml::from_str(&sources.read_source_path(&crate::config::resolve(&root, cfg))?)?
        }
        None => DynamodbAccessBudgetsOptions::default(),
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
        let raw = sources.read_source_path(&resolved)?;
        inputs.push((
            relative_slash_path(&root, &resolved),
            parse_sanitized_metrics(&resolved, &raw)?,
        ));
    }
    evaluate_metrics_report(&inputs, &eval_opts)
}
