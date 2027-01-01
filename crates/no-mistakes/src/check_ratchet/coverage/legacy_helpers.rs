mod plan;
mod standalone;
use super::{is_indexable, BaselineCoverage, SqlScopes};
use crate::check_ratchet::{BaselineDocument, BaselineRun};
use crate::codebase::{
    check_facts::CheckFactMap,
    dependencies::graph::{DepGraph, EdgeKind, NodeId},
    postgres::EmbeddedSqlOptions,
    rules::{postgres_explicit_columns, postgres_sql_shape_policy},
    ts_source::{relative_slash_path, SourceStore},
};
use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub use plan::prepare_legacy_ownerless_plan;
pub use standalone::{build_legacy_ownerless_graph, LegacyOwnerlessGraphInputs};

type CandidateEntries = BTreeMap<String, BTreeMap<PathBuf, BTreeSet<String>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LocalSqlCapability {
    ExecutesSql,
    StandaloneFragments,
    None,
}

impl BaselineCoverage {
    #[doc(hidden)]
    pub fn resolve_legacy_ownerless(
        &mut self,
        config: &NoMistakesConfig,
        facts: &CheckFactMap,
        graph: Option<&DepGraph>,
        baseline: Option<&BaselineRun>,
        sources: &SourceStore,
        live_catalog: bool,
    ) {
        if let Self::Complete { scopes, .. } = self {
            let completed = config.unused_allow_policies.completed_queue_audits();
            scopes.allow_audits.extend(completed.cloned());
            scopes.deferred_shapes.clone_from(&facts.baseline_sql_gaps);
            scopes.recovered_ownerless = recover(
                scopes,
                config,
                facts,
                graph,
                baseline.and_then(BaselineRun::document),
                sources,
                live_catalog,
            );
        }
    }
}

fn recover(
    scopes: &SqlScopes,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    graph: Option<&DepGraph>,
    baseline: Option<&BaselineDocument>,
    sources: &SourceStore,
    live_catalog: bool,
) -> BTreeSet<(String, PathBuf, String)> {
    let candidates = plan::collect_candidates(scopes, baseline);
    if candidates.is_empty() {
        return BTreeSet::new();
    }
    let Some(graph) = graph else {
        return BTreeSet::new();
    };
    let import_edges: HashSet<EdgeKind> = [
        EdgeKind::Import,
        EdgeKind::DynamicImport,
        EdgeKind::ConditionalDynamicImport,
        EdgeKind::Require,
        EdgeKind::ConditionalRequire,
        EdgeKind::WorkspaceImport,
    ]
    .into_iter()
    .collect();
    let mut recovered = BTreeSet::new();
    let mut shape_fragment_candidates: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for (rule, helpers) in candidates {
        let options = scopes.embedded_options_for(&rule);
        if has_uncovered_opaque(scopes, facts, &rule) {
            continue;
        }
        for (helper, fingerprints) in helpers {
            if !facts.ts.contains_key(&helper)
                || has_uncovered_importer(scopes, graph, &import_edges, &rule, &helper)
            {
                continue;
            }
            match inspect_prepared_helper(&helper, &options, facts, &rule) {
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
            standalone::fingerprints(&scopes.root, config, &helpers, facts, sources, live_catalog)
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

fn has_uncovered_opaque(scopes: &SqlScopes, facts: &CheckFactMap, rule: &str) -> bool {
    facts.ts.iter().any(|(path, file)| {
        if !is_indexable(path) {
            return false;
        }
        let rel = relative_slash_path(&scopes.root, path);
        !scopes.embedded_covers(Some(rule), path, &rel)
            && (file.parse_error.is_some() || file.ts.imports.iter().any(|import| import.computed))
    })
}

fn has_uncovered_importer(
    scopes: &SqlScopes,
    graph: &DepGraph,
    import_edges: &HashSet<EdgeKind>,
    rule: &str,
    helper: &Path,
) -> bool {
    graph
        .dependents_of(&[NodeId::file(helper)], None, Some(import_edges))
        .into_iter()
        .any(|entry| match entry.node {
            NodeId::File(importer) => {
                let rel = relative_slash_path(&scopes.root, &importer);
                !scopes.embedded_covers(Some(rule), &importer, &rel)
            }
            _ => false,
        })
}

fn inspect_prepared_helper(
    path: &Path,
    options: &[&EmbeddedSqlOptions],
    facts: &CheckFactMap,
    rule: &str,
) -> LocalSqlCapability {
    let Some(file) = facts.ts.get(path) else {
        return LocalSqlCapability::ExecutesSql;
    };
    if file.parse_error.is_some() {
        return LocalSqlCapability::ExecutesSql;
    }
    let mut has_fragments = false;
    for opts in options {
        let Ok(embedded) =
            (crate::codebase::postgres_analysis::hooks().embedded_sql)(facts, path, opts)
        else {
            return LocalSqlCapability::ExecutesSql;
        };
        if !embedded.calls.is_empty()
            || !embedded.unproven_member_queries.is_empty()
            || !embedded.runtime_loop_appends.is_empty()
            // Explicit columns can report directly on unexecuted parameter appends.
            || (rule == postgres_explicit_columns::RULE_ID
                && !embedded.param_append_fragments.is_empty())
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
}
