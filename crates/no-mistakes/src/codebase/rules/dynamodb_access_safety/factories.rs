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
