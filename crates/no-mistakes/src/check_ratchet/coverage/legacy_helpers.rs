mod reverse_imports;
mod standalone;

use super::{is_indexable, BaselineCoverage, SqlScopes};
use crate::check_ratchet::BaselineDocument;
use crate::codebase::{
    analysis_session::AnalysisSession,
    check_facts::CheckFactPlan,
    postgres::{extract_embedded_sql_from_program, EmbeddedSqlOptions},
    rules::postgres_sql_shape_policy,
    ts_resolver::normalize_path,
    ts_source::SourceStore,
};
use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type CandidateEntries = BTreeMap<String, BTreeMap<PathBuf, BTreeSet<String>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LocalSqlCapability {
    ExecutesSql,
    StandaloneFragments,
    None,
}

impl BaselineCoverage {
    pub(in crate::check_ratchet) fn with_legacy_ownerless_recovery(
        mut self,
        config: &NoMistakesConfig,
        plan: &CheckFactPlan,
        baseline: Option<&BaselineDocument>,
        session: &AnalysisSession,
    ) -> Self {
        if let Self::Complete { scopes, .. } = &mut self {
            scopes.recovered_ownerless = recover(scopes, config, plan, baseline, session);
        }
        self
    }
}

fn recover(
    scopes: &SqlScopes,
    config: &NoMistakesConfig,
    plan: &CheckFactPlan,
    baseline: Option<&BaselineDocument>,
    session: &AnalysisSession,
) -> BTreeSet<(String, PathBuf, String)> {
    let candidates = collect_candidates(scopes, baseline);
    if candidates.is_empty() {
        return BTreeSet::new();
    }
    let visible = session.visible_paths(&scopes.root);
    let sources = visible.source_store_for(&scopes.root);
    let visible_paths: crate::fx::PathSet = visible
        .paths_for(&scopes.root)
        .iter()
        .map(|path| normalize_path(path))
        .collect();
    let reverse = reverse_imports::build(
        scopes,
        &visible_paths,
        &sources,
        plan.query_annotation_catalog.as_deref(),
        session,
    );
    let mut recovered = BTreeSet::new();
    let mut shape_fragment_candidates: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for (rule, helpers) in candidates {
        let options = scopes.embedded_options_for(&rule);
        if reverse.has_uncovered_opaque(scopes, &rule) {
            continue;
        }
        for (helper, fingerprints) in helpers {
            if !visible_paths.contains(&helper)
                || reverse.has_uncovered_importer(scopes, &rule, &helper)
            {
                continue;
            }
            match inspect_helper(&helper, &options, &sources, session) {
                LocalSqlCapability::ExecutesSql => {}
                LocalSqlCapability::StandaloneFragments
                    if rule == postgres_sql_shape_policy::RULE_ID =>
                {
                    shape_fragment_candidates
                        .entry(helper)
                        .or_default()
                        .extend(fingerprints);
                }
                LocalSqlCapability::None | LocalSqlCapability::StandaloneFragments => {
                    for fp in fingerprints {
                        recovered.insert((rule.clone(), helper.clone(), fp));
                    }
                }
            }
        }
    }
    if !shape_fragment_candidates.is_empty() {
        let helpers: Vec<PathBuf> = shape_fragment_candidates.keys().cloned().collect();
        if let Some(local_fps) =
            standalone::fingerprints(&scopes.root, config, plan, &helpers, &sources, session)
        {
            for (helper, fingerprints) in shape_fragment_candidates {
                let local = local_fps.get(&helper);
                for fp in fingerprints {
                    if !local.is_some_and(|fps| fps.contains(&fp)) {
                        recovered.insert((
                            postgres_sql_shape_policy::RULE_ID.to_owned(),
                            helper.clone(),
                            fp,
                        ));
                    }
                }
            }
        }
    }
    recovered
}

fn collect_candidates(scopes: &SqlScopes, baseline: Option<&BaselineDocument>) -> CandidateEntries {
    let mut candidates: CandidateEntries = BTreeMap::new();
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
            .entry(normalize_path(&path))
            .or_default()
            .insert(entry.fingerprint.clone());
    }
    candidates
}

fn inspect_helper(
    path: &Path,
    options: &[&EmbeddedSqlOptions],
    sources: &SourceStore,
    session: &AnalysisSession,
) -> LocalSqlCapability {
    sources
        .read_path(path)
        .ok()
        .and_then(|source| {
            session
                .with_recovered_program(path, &source, |program, text, parse_error| {
                    if parse_error.is_some() {
                        return LocalSqlCapability::ExecutesSql;
                    }
                    let mut has_fragments = false;
                    for opts in options {
                        let embedded = extract_embedded_sql_from_program(path, program, text, opts);
                        if !embedded.calls.is_empty()
                            || !embedded.unproven_member_queries.is_empty()
                            || !embedded.runtime_loop_appends.is_empty()
                            || !embedded.param_append_fragments.is_empty()
                        {
                            return LocalSqlCapability::ExecutesSql;
                        }
                        has_fragments |= !embedded.fragments.is_empty();
                    }
                    if has_fragments {
                        LocalSqlCapability::StandaloneFragments
                    } else {
                        LocalSqlCapability::None
                    }
                })
                .ok()
        })
        .unwrap_or(LocalSqlCapability::ExecutesSql)
}
