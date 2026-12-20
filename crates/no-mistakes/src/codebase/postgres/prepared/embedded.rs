use super::{fragments, EmbeddedSqlParseFailure, PreparationError, PreparedPostgresFacts};
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::postgres::statement_facts::SqlLocationDemand;
use crate::codebase::postgres::statements::StatementPolicySources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod demand;
mod errors;
use errors::{preparation_error, record_parse_failure};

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
        let source = std::cell::LazyCell::new(|| sources.read_source_path(path));
        let rust = std::cell::OnceCell::new();
        if extension == Some("rs")
            && plan
                .postgres_held_scans
                .iter()
                .any(|scan| scan.includes(path))
        {
            prepare_held(path, source.as_deref(), &rust, out);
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
                    (*source).clone().map(|source| match extension {
                        Some("py") => super::python_sql::extract(&source, plan.baseline_ratchet)
                            .map(|(calls, literals)| {
                                if !literals.is_empty() {
                                    out.ratchet_python_literals.insert(path.clone(), literals);
                                }
                                calls
                            })
                            .map_err(|error| format!("could not analyze Python SQL: {error}")),
                        _ => rust
                            .get_or_init(|| syn::parse_file(&source))
                            .as_ref()
                            .map_err(Clone::clone)
                            .and_then(super::rust_sql::parsed_calls)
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

fn prepare_held(
    path: &Path,
    source: Result<&str, &Arc<std::io::Error>>,
    parsed: &std::cell::OnceCell<syn::Result<syn::File>>,
    out: &mut PreparedPostgresFacts,
) {
    let sites = source
        .map_err(|error| format!("Could not read Rust source: {error}"))
        .and_then(|text| {
            parsed
                .get_or_init(|| syn::parse_file(text))
                .as_ref()
                .map(super::held::collect)
                .map_err(|error| format!("Could not parse Rust source: {error}"))
        });
    out.held.insert(path.to_owned(), sites);
}
