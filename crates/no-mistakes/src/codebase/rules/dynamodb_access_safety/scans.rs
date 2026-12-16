use super::{is_dynamodb_source, Options, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::path_filter::retain_scoped;
use crate::codebase::rules::selected_rule_files_matching_with_sources;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use crate::config::v2::NoMistakesConfig;
use anyhow::{Context, Result};
use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoLanguage};
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use no_mistakes_dynamodb_engine::ts::has_ts_dynamodb_hint;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn normalized_wrappers(wrappers: &[String]) -> Vec<String> {
    let mut out = wrappers.to_vec();
    out.sort();
    out.dedup();
    out
}

pub fn required_scans(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeMap<PathBuf, Vec<Vec<String>>>>> {
    let mut scans: BTreeMap<PathBuf, Vec<Vec<String>>> = BTreeMap::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        options.validate()?;
        let mut selected = selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            is_dynamodb_source,
        )?;
        retain_scoped(root, RULE_ID, &options.include, &options.exclude, &mut selected)?;
        let wrappers = normalized_wrappers(&options.custom_wrappers);
        let mut has_sender = false;
        for file in selected {
            if file.extension().and_then(|e| e.to_str()) == Some("rs") {
                continue;
            }
            let Ok(source) = sources.read_source_path(&file) else {
                continue;
            };
            if has_ts_dynamodb_hint(&source, &wrappers) {
                has_sender |= source.contains("send");
                let entry = scans.entry(file).or_default();
                if !entry.contains(&wrappers) {
                    entry.push(wrappers.clone());
                }
            }
        }
        if has_sender {
            super::factories::include_providers(files, sources, &wrappers, &mut scans);
        }
    }
    Ok(Arc::new(scans))
}

pub(super) fn extract_ts_from_facts(
    file: &Path,
    rel: &str,
    source: &str,
    wrappers: &[String],
    facts: Option<&CheckFactMap>,
    resolver: &crate::codebase::ts_resolver::ImportResolver<'_>,
) -> anyhow::Result<DynamoFileFacts> {
    if !has_ts_dynamodb_hint(source, wrappers) {
        return Ok(DynamoFileFacts {
            file: rel.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: None,
        });
    }
    let Some(file_facts) = facts.and_then(|map| map.ts.get(file)) else {
        anyhow::bail!("{RULE_ID}: missing prepared facts for {rel}");
    };
    if let Some(parse_err) = &file_facts.parse_error {
        return Ok(DynamoFileFacts {
            file: rel.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: Some(parse_err.clone()),
        });
    }
    facts.and_then(|map| super::factories::project(map, file, wrappers, resolver))
        .with_context(|| format!("{RULE_ID}: missing prepared DynamoDB scan for {rel}"))
}

pub(super) fn rust_facts_from_source(rel: &str, source: &str, wrappers: &[String]) -> DynamoFileFacts {
    let _ = relative_slash_path;
    no_mistakes_dynamodb_engine::rust::extract_rust_file_facts(rel, source, wrappers)
}

pub(super) fn push_facts(
    facts: &DynamoFileFacts,
    unanalyzable: Unanalyzable,
    extracted: &mut Vec<DynamoFileFacts>,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if let Some(parse_err) = &facts.parse_error {
        diagnostics.unanalyzable(
            unanalyzable,
            RuleFinding {
                rule: RULE_ID.to_owned(),
                file: facts.file.clone(),
                line: 1,
                message: format!("Cannot verify {RULE_ID}: {parse_err}"),
                import: None,
                target: Some("unanalyzable".to_owned()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
        );
    }
    extracted.push(facts.clone());
}

pub(super) fn load_schema(
    root: &Path,
    options: &Options,
    sources: &SourceStore,
) -> Result<Option<DynamoSchema>> {
    if let Some(inline) = &options.schema {
        return Ok(Some(inline.clone()));
    }
    let Some(path_str) = options.schema_path.as_deref() else {
        return Ok(None);
    };
    let resolved = crate::config::resolve(root, Path::new(path_str));
    let content = sources
        .read_source_path(&resolved)
        .with_context(|| format!("read DynamoDB schema {}", resolved.display()))?;
    DynamoSchema::parse_str(&resolved, &content).map(Some)
}
