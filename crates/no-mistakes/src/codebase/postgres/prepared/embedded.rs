use super::{fragments, EmbeddedSqlParseFailure, PreparationError, PreparedPostgresFacts};
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::postgres::statement_facts::SqlLocationDemand;
use crate::codebase::postgres::statements::StatementPolicySources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod demand;
mod errors;
mod non_ts;
#[cfg(test)]
mod non_ts_tests;
use errors::preparation_error;
use non_ts::{is_non_ts_extension, prepare_file, NonTsCallCache, NonTsInput};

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
        let native_held_lang = extension.and_then(super::native_held::lang_for_extension);
        if !typescript && !is_non_ts_extension(extension) && native_held_lang.is_none() {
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
        } else if let Some(lang) = native_held_lang {
            if plan
                .postgres_held_scans
                .iter()
                .any(|scan| scan.includes(path))
            {
                prepare_native_held(path, lang, source.as_deref(), out);
            }
        }
        if !typescript && !is_non_ts_extension(extension) {
            continue;
        }
        let non_ts_calls = NonTsCallCache::new();
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        // Executions serve only the unbounded-identifier rule; without it the
        // other Rust SQL rules never pay for the execution records. The flow
        // analysis itself always runs because it enriches the shared call
        // records every Rust SQL rule reads. The gate is a union across
        // profiles because extraction is cached per file.
        let collect_executions = plan.embedded_sql_options.iter().any(|profile| {
            plan.embedded_sql_rule_ids
                .get(profile)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .any(|scan| {
                    scan.rule_id == crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER
                })
        });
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
            let non_ts_file;
            let file = if !typescript {
                if !super::supports_non_ts_sql(path, profile) {
                    continue;
                }
                match prepare_file(
                    &NonTsInput {
                        path,
                        rel: &rel,
                        extension,
                        source: &source,
                        rust: &rust,
                        cache: &non_ts_calls,
                        baseline_ratchet: plan.baseline_ratchet,
                        collect_executions,
                    },
                    profile,
                    scans,
                    out,
                ) {
                    Ok(file) => {
                        non_ts_file = file;
                        Ok(non_ts_file.as_ref())
                    }
                    Err(error) => Err(error),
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

fn prepare_native_held(
    path: &Path,
    lang: super::native_held::NativeLang,
    source: Result<&str, &Arc<std::io::Error>>,
    out: &mut PreparedPostgresFacts,
) {
    let sites = source
        .map_err(|error| format!("Could not read {} source: {error}", lang.label()))
        .and_then(|text| super::native_held::collect_source(lang, text));
    out.native_held.insert(path.to_owned(), sites);
}
