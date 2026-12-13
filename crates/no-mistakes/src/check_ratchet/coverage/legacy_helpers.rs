mod reverse_imports;

use super::{is_indexable, BaselineCoverage, SqlScopes};
use crate::check_ratchet::BaselineDocument;
use crate::codebase::{
    analysis_session::AnalysisSession,
    postgres::{extract_embedded_sql_from_program, EmbeddedSqlOptions},
    ts_resolver::normalize_path,
    ts_source::SourceStore,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl BaselineCoverage {
    pub(in crate::check_ratchet) fn with_legacy_ownerless_recovery(
        mut self,
        baseline: Option<&BaselineDocument>,
        session: &AnalysisSession,
    ) -> Self {
        if let Self::Complete { scopes, .. } = &mut self {
            scopes.recovered_ownerless = recover(scopes, baseline, session);
        }
        self
    }
}

fn recover(
    scopes: &SqlScopes,
    baseline: Option<&BaselineDocument>,
    session: &AnalysisSession,
) -> BTreeMap<String, BTreeSet<PathBuf>> {
    let candidates = collect_candidates(scopes, baseline);
    if candidates.is_empty() {
        return BTreeMap::new();
    }
    let visible = session.visible_paths(&scopes.root);
    let sources = visible.source_store_for(&scopes.root);
    let visible_paths: crate::fx::PathSet = visible
        .paths_for(&scopes.root)
        .iter()
        .map(|path| normalize_path(path))
        .collect();
    let reverse = reverse_imports::build(scopes, &visible_paths, &sources, session);
    let mut recovered: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for (rule, helpers) in candidates {
        let options = scopes.embedded_options_for(&rule);
        if reverse.has_uncovered_opaque(scopes, &rule) {
            continue;
        }
        for helper in helpers {
            if visible_paths.contains(&helper)
                && !helper_executes_sql(&helper, &options, &sources, session)
                && !reverse.has_uncovered_importer(scopes, &rule, &helper)
            {
                recovered.entry(rule.clone()).or_default().insert(helper);
            }
        }
    }
    recovered
}

fn collect_candidates(
    scopes: &SqlScopes,
    baseline: Option<&BaselineDocument>,
) -> BTreeMap<String, BTreeSet<PathBuf>> {
    let mut candidates: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    let Some(baseline) = baseline else {
        return candidates;
    };
    for entry in &baseline.entries {
        let Some(rule) = entry
            .analysis_profiles
            .is_empty()
            .then(|| entry.kind.strip_prefix("advisory:"))
            .flatten()
            .filter(|rule| {
                rule.starts_with("postgres-") && !scopes.embedded_options_for(rule).is_empty()
            })
        else {
            continue;
        };
        let Some(path) = scopes
            .external_tests
            .resolve(&scopes.root, &entry.kind, &entry.file)
            .filter(|path| {
                is_indexable(path) && !scopes.embedded_covers(Some(rule), path, &entry.file)
            })
        else {
            continue;
        };
        candidates
            .entry(rule.to_owned())
            .or_default()
            .insert(normalize_path(&path));
    }
    candidates
}

fn helper_executes_sql(
    path: &Path,
    options: &[&EmbeddedSqlOptions],
    sources: &SourceStore,
    session: &AnalysisSession,
) -> bool {
    sources
        .read_path(path)
        .ok()
        .and_then(|source| {
            session
                .with_recovered_program(path, &source, |program, text, parse_error| {
                    parse_error.is_some()
                        || options.iter().any(|opts| {
                            let embedded =
                                extract_embedded_sql_from_program(path, program, text, opts);
                            !embedded.calls.is_empty()
                                || !embedded.unproven_member_queries.is_empty()
                        })
                })
                .ok()
        })
        .unwrap_or(true)
}
