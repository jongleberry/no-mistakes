use super::{fragments, EmbeddedSqlParseFailure, PreparationError, PreparedPostgresFacts};
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::postgres::statement_facts::SqlLocationDemand;
use crate::codebase::postgres::statements::StatementPolicySources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod demand;

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    plan: &CheckFactPlan,
    facts: &CheckFactMap,
    demand: SqlLocationDemand,
    out: &mut PreparedPostgresFacts,
) {
    let observer = crate::diagnostics::current();
    if let Some(observer) = &observer {
        observer.increment("postgres.prepared.embedded_batches", 1);
    }
    for path in files {
        let typescript = crate::codebase::dependencies::extract::is_indexable(path);
        let extension = path.extension().and_then(|extension| extension.to_str());
        if !typescript && !matches!(extension, Some("rs" | "py")) {
            continue;
        }
        let non_ts_calls = std::cell::OnceCell::new();
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        for profile in &plan.embedded_sql_options {
            let scans = plan
                .embedded_sql_rule_ids
                .get(profile)
                .map(Vec::as_slice)
                .unwrap_or_default();
            // Keep extraction broad for imported helpers; only consumer-owned
            // SQL projections follow the union of configured rule scans.
            if !scans.is_empty()
                && !scans.iter().any(|scan| {
                    (typescript || scan.non_ts_application.is_some()) && scan.paths.includes(&rel)
                })
                && !plan
                    .legacy_ownerless_helper_paths
                    .contains(&crate::codebase::ts_resolver::normalize_path(path))
            {
                continue;
            }
            let projection = demand::for_profile(plan, scans);
            let demand = if profile.track_lookup_key_bindings
                || plan.baseline_ratchet
                || projection.catalog_counts_complexity
            {
                SqlLocationDemand::Full
            } else {
                demand
            };
            let file = if !typescript {
                if !super::supports_non_ts_sql(path, profile) {
                    continue;
                }
                let calls = non_ts_calls.get_or_init(|| {
                    sources
                        .read_source_path(path)
                        .map(|source| match extension {
                            Some("py") => {
                                super::python_sql::extract(&source, plan.baseline_ratchet)
                                    .map(|(calls, literals)| {
                                        if !literals.is_empty() {
                                            out.ratchet_python_literals
                                                .insert(path.clone(), literals);
                                        }
                                        calls
                                    })
                                    .map_err(|error| {
                                        format!("could not analyze Python SQL: {error}")
                                    })
                            }
                            _ => super::rust_sql::calls(&source)
                                .map_err(|error| format!("could not analyze Rust SQL: {error}")),
                        })
                });
                let (calls, parsed_ok) = match calls.as_ref() {
                    Ok(Ok(calls)) => (Ok(calls.as_slice()), true),
                    Ok(Err(error)) => {
                        record_parse_failure(out, path, &rel, scans, error.clone());
                        (Ok(&[][..]), false)
                    }
                    Err(error) => (Err(error), false),
                };
                match calls {
                    Ok(calls) => {
                        let calls: Vec<_> = calls
                            .iter()
                            .filter(|call| profile.executor_names.contains(&call.callee))
                            .cloned()
                            .collect();
                        let file = super::super::EmbeddedSqlFileFacts {
                            path: path.clone(),
                            call_spans: calls.iter().map(|call| call.execution_range).collect(),
                            calls,
                            ..Default::default()
                        };
                        if parsed_ok
                            && scans
                                .iter()
                                .any(|scan| scan.includes_ratchet_site(profile, path, &rel))
                        {
                            out.ratchet_non_ts.insert((path.clone(), profile.clone()));
                        }
                        let stored = out
                            .non_ts_embedded
                            .entry((path.clone(), profile.clone()))
                            .or_insert_with(|| Arc::new(file));
                        Ok(Arc::as_ref(stored))
                    }
                    Err(error) => Err(anyhow::anyhow!("{error}")),
                }
            } else {
                facts.embedded_sql(path, profile)
            };
            if plan.postgres_fragments {
                let entry = file
                    .as_ref()
                    .map(|file| {
                        if let Some(observer) = &observer {
                            observer.increment("postgres.prepared.fragment_projections", 1);
                        }
                        Arc::new(fragments::collect(file))
                    })
                    .map_err(preparation_error);
                out.fragments.insert((path.clone(), profile.clone()), entry);
            }
            if !projection.statements_requested {
                continue;
            }
            let entry = file
                .map(|file| {
                    if let Some(observer) = &observer {
                        observer.increment("postgres.prepared.statement_projections", 1);
                    }
                    let statements = super::super::collect::dml::embedded_call_facts_with_policy(
                        file,
                        plan.postgres_bounds,
                        projection.variants_only,
                        demand,
                        StatementPolicySources {
                            collect_lock_inventory: plan.postgres_lock_inventory,
                            collect_json_writes: plan.postgres_json_writes,
                            collect_duplicate_keyed_lookups: plan.postgres_duplicate_keyed_lookups,
                            collect_view_uses: plan.postgres_view_uses,
                            collect_index_probes: plan.postgres_index_probes,
                            collect_body_bounds: plan.postgres_body_bounds,
                            collect_lookup_steps: profile.track_lookup_key_bindings,
                            collect_plan_queries: projection.collect_plan_queries,
                            collect_grouping: plan.postgres_grouping,
                            ..Default::default()
                        },
                    );
                    if let Some(observer) = &observer {
                        observer.increment(
                            "postgres.prepared.statement_records",
                            statements.len() as u64,
                        );
                    }
                    Arc::new(statements)
                })
                .map_err(|error| preparation_error(&error));
            out.embedded.insert((path.clone(), profile.clone()), entry);
        }
    }
}

fn preparation_error(error: &anyhow::Error) -> Arc<PreparationError> {
    Arc::new(PreparationError {
        message: Arc::from(format!("failed to collect PostgreSQL facts: {error}")),
        source_kind: None,
    })
}

fn record_parse_failure(
    out: &mut PreparedPostgresFacts,
    path: &Path,
    relative: &str,
    scans: &[crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan],
    message: String,
) {
    out.embedded_parse_failures.extend(
        scans
            .iter()
            .filter(|scan| scan.paths.includes(relative))
            .filter_map(|scan| scan.non_ts_application.as_ref())
            .map(|application| EmbeddedSqlParseFailure {
                application: Arc::clone(application),
                path: path.to_path_buf(),
                message: message.clone(),
            }),
    );
}
