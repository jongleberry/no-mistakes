use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_resolver::{ImportResolver, TsConfig};
use no_mistakes_core::fx::PathSet;
use no_mistakes_dynamodb_engine::facts::DynamoFileFacts;
use no_mistakes_dynamodb_engine::ts::{PreparedDynamoFile, ProviderLookup};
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
    root: &Path,
    map: &CheckFactMap,
    file: &Path,
    wrappers: &[String],
    resolver: &ImportResolver<'_>,
) -> Option<DynamoFileFacts> {
    let prepared = |path: &Path| {
        let boxed = map.ts.get(path)?.dynamodb_access_safety.as_ref()?;
        let scans = boxed
            .downcast_ref::<Vec<(Vec<String>, PreparedDynamoFile)>>()
            .expect("dynamodb_access_safety slot type mismatch");
        scans
            .iter()
            .find(|(w, _)| w == wrappers)
            .map(|(_, scan)| scan)
    };
    let lookup = |source: &str| {
        let target = resolver.resolve(source, file)?;
        if let Some(scan) = prepared(&target) {
            return Some(ProviderLookup::Prepared(scan));
        }
        let op_err = map.ts.get(&target)?.ts.operational_error.as_deref()?;
        let detail = op_err.split_once(": ").map_or(op_err, |(_, tail)| tail);
        let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, &target);
        Some(ProviderLookup::Unreadable(format!(
            "could not read imported provider `{rel}`: {detail}"
        )))
    };
    Some(prepared(file)?.project(lookup))
}

// Scope limits findings, not the evidence for a selected sender. Prepare SDK
// exports in the same fact pass, never evaluate support files as rule targets.
pub(crate) fn include_providers(
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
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
        // Unreadable TS files are scheduled so `CheckFactMap` records their read error
        // and `factories::project` surfaces it when a selected sender imports them.
        // ast-grep-ignore: no-discarded-source-read
        let should_scan = match sources.read_source_path(file) {
            Ok(s) => {
                s.contains("export")
                    && (s.contains("@aws-sdk/client-dynamodb")
                        || s.contains("@aws-sdk/lib-dynamodb"))
            }
            Err(_) => true,
        };
        if should_scan {
            scans
                .entry(file.clone())
                .or_default()
                .push(wrappers.to_vec());
        }
    }
}
