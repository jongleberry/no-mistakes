use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use crate::fx::PathSet;
use no_mistakes_dynamodb_engine::facts::DynamoFileFacts;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn resolver(
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
) -> ImportResolver<'static> {
    let visible = Arc::new(PathSet::from_iter(files.iter().cloned()));
    let config = Arc::new(TsConfig::default());
    match session {
        Some(session) => ImportResolver::new_owned_in_session(config, visible, session),
        None => ImportResolver::new_owned(config).with_owned_visible(visible),
    }
}

pub(crate) fn project(
    map: &CheckFactMap,
    file: &Path,
    wrappers: &[String],
    resolver: &ImportResolver<'_>,
) -> Option<DynamoFileFacts> {
    let prepared = |path: &Path| {
        map.ts
            .get(path)?
            .dynamodb_access_safety
            .iter()
            .find(|(w, _)| w == wrappers)
            .map(|(_, scan)| scan)
    };
    Some(prepared(file)?.project(|source| prepared(&resolver.resolve(source, file)?)))
}

// Scope limits findings, not the evidence for a selected sender. Prepare SDK
// exports in the same fact pass, never evaluate support files as rule targets.
pub(crate) fn include_providers(
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    wrappers: &[String],
    scans: &mut std::collections::BTreeMap<PathBuf, Vec<Vec<String>>>,
) {
    for file in files.iter().filter(|p| {
        super::is_dynamodb_source(p)
            && super::prepared::language(p)
                == no_mistakes_dynamodb_engine::facts::DynamoLanguage::TypeScript
    }) {
        if scans
            .get(file)
            .is_some_and(|sets| sets.iter().any(|w| w == wrappers))
        {
            continue;
        }
        if sources.read_source_path(file).is_ok_and(|s| {
            s.contains("export")
                && (s.contains("@aws-sdk/client-dynamodb") || s.contains("@aws-sdk/lib-dynamodb"))
        }) {
            scans
                .entry(file.clone())
                .or_default()
                .push(wrappers.to_vec());
        }
    }
}
