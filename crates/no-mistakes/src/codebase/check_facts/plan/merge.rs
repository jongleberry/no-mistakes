use super::{rule_scans::merge_embedded_sql_rule_ids, CheckFactPlan};
use crate::codebase::rules::call_policy::ArgumentFactScope;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn merge_paths(dst: &mut Arc<BTreeSet<PathBuf>>, src: &Arc<BTreeSet<PathBuf>>) {
    if !src.is_empty() && !Arc::ptr_eq(dst, src) {
        Arc::make_mut(dst).extend(src.iter().cloned());
    }
}

impl CheckFactPlan {
    pub fn include(&mut self, other: Self) {
        self.component_calls = ArgumentFactScope::merge(
            self.component_calls.as_ref(),
            other.component_calls.as_ref(),
        );
        self.forbidden_call_arguments = ArgumentFactScope::merge(
            self.forbidden_call_arguments.as_ref(),
            other.forbidden_call_arguments.as_ref(),
        );
        self.merge_head_calls_only(&other);
        self.merge_location_demand(&other);
        super::super::family_scope::include_scopes(self, &other);
        self.merge_call_site_paths(&other);
        self.playwright_fixture_support |= other.playwright_fixture_support;
        self.test_reliability_project_lists |= other.test_reliability_project_lists;
        self.playwright_test_flow |= other.playwright_test_flow;
        merge_paths(&mut self.test_body_paths, &other.test_body_paths);
        merge_paths(&mut self.nested_control_paths, &other.nested_control_paths);
        merge_paths(
            &mut self.shared_pending_id_paths,
            &other.shared_pending_id_paths,
        );
        self.retry_idempotency |= other.retry_idempotency;
        if !other.test_reliability_paths.is_empty() {
            let paths = Arc::make_mut(&mut self.test_reliability_paths);
            for (path, demand) in other.test_reliability_paths.iter() {
                paths.entry(path.clone()).or_default().include(*demand);
            }
        }
        if !other.vitest_default_exclude_paths.is_empty() {
            Arc::make_mut(&mut self.vitest_default_exclude_paths)
                .extend(other.vitest_default_exclude_paths.iter().cloned());
        }
        if !other.csp_allowed_origins_paths.is_empty() {
            Arc::make_mut(&mut self.csp_allowed_origins_paths)
                .extend(other.csp_allowed_origins_paths.iter().cloned());
        }
        if !other.dynamodb_access_safety_scans.is_empty() {
            let scans = Arc::make_mut(&mut self.dynamodb_access_safety_scans);
            for (path, wrapper_sets) in other.dynamodb_access_safety_scans.iter() {
                let entry = scans.entry(path.clone()).or_default();
                for wrappers in wrapper_sets {
                    if !entry.contains(wrappers) {
                        entry.push(wrappers.clone());
                    }
                }
            }
        }
        if !other.complexity_paths.is_empty() {
            let paths = Arc::make_mut(&mut self.complexity_paths);
            for (path, demand) in other.complexity_paths.iter() {
                paths.entry(path.clone()).or_default().include(*demand);
            }
        }
        Arc::make_mut(&mut self.csharp_attribute_paths)
            .extend(other.csharp_attribute_paths.iter().cloned());
        if !other.lint_suppression_paths.is_empty() {
            Arc::make_mut(&mut self.lint_suppression_paths)
                .extend(other.lint_suppression_paths.iter().cloned());
        }
        if !other.native_boundary_paths.is_empty() {
            Arc::make_mut(&mut self.native_boundary_paths)
                .extend(other.native_boundary_paths.iter().cloned());
        }
        Arc::make_mut(&mut self.postgres_executor_warning_scans)
            .extend(other.postgres_executor_warning_scans.iter().cloned());
        self.imports |= other.imports;
        self.query_annotation_heads |= other.query_annotation_heads;
        crate::codebase::postgres_analysis::identifier_plan::merge(
            &mut self.sql_identifier_profiles,
            other.sql_identifier_profiles,
        );
        self.companion_import_plans = super::super::merge_companion_import_plans(
            &self.companion_import_plans,
            &other.companion_import_plans,
        );
        if !other.production_import_paths.is_empty() {
            if self.production_import_paths.is_empty() {
                self.production_import_paths = other.production_import_paths;
            } else if !Arc::ptr_eq(
                &self.production_import_paths,
                &other.production_import_paths,
            ) {
                Arc::make_mut(&mut self.production_import_paths)
                    .extend(other.production_import_paths.iter().cloned());
            }
        }
        if other.query_annotation {
            if self.query_annotation {
                self.query_annotation_options = match (
                    self.query_annotation_options.take(),
                    other.query_annotation_options,
                ) {
                    (Some(mut existing), Some(additional)) => {
                        existing.extend(additional);
                        existing.sort();
                        existing.dedup();
                        Some(existing)
                    }
                    _ => None,
                };
            } else {
                self.query_annotation_options = other.query_annotation_options;
            }
            self.query_annotation = true;
        }
        if self.query_annotation_catalog.is_none() {
            self.query_annotation_catalog = other.query_annotation_catalog;
        }
        self.legacy_symbol_paths.extend(other.legacy_symbol_paths);
        self.react_usages |= other.react_usages;
        self.queue_factory_names.extend(other.queue_factory_names);
        self.queue_factory_names.sort();
        self.queue_factory_names.dedup();
        // Config load already rejects conflicting roles, so a merge error keeps the first plan.
        let merged = self.queue_factory_roles.merge(&other.queue_factory_roles);
        debug_assert!(
            merged.is_ok(),
            "conflicting queue factory roles: {merged:?}"
        );
        if self.integration_runner_configs.is_none() {
            self.integration_runner_configs = other.integration_runner_configs;
        }
        self.dynamic_imports |= other.dynamic_imports;
        self.nextjs_caching |= other.nextjs_caching;
        self.nextjs_caching_low |= other.nextjs_caching_low;
        self.source |= other.source;
        self.raw_source |= other.raw_source;
        self.postgres_schema |= other.postgres_schema;
        self.postgres_query_complexity |= other.postgres_query_complexity;
        self.postgres_embedded_query_complexity |= other.postgres_embedded_query_complexity;
        self.postgres_sql_failure_lines |= other.postgres_sql_failure_lines;
        self.postgres_catalog_usage |= other.postgres_catalog_usage;
        if !other.postgres_explain_write_rollback_paths.is_empty() {
            Arc::make_mut(&mut self.postgres_explain_write_rollback_paths)
                .extend(other.postgres_explain_write_rollback_paths.iter().cloned());
        }
        self.postgres_importer_evidence |= other.postgres_importer_evidence;
        self.embedded_sql |= other.embedded_sql;
        self.embedded_sql_options.extend(other.embedded_sql_options);
        self.embedded_sql_options.sort();
        self.embedded_sql_options.dedup();
        self.baseline_ratchet |= other.baseline_ratchet;
        merge_embedded_sql_rule_ids(&mut self.embedded_sql_rule_ids, other.embedded_sql_rule_ids);
        self.postgres_schema_catalog_paths
            .extend(other.postgres_schema_catalog_paths);
        self.postgres_schema_catalog_paths.sort();
        self.postgres_schema_catalog_paths.dedup();
        self.postgres_held_scans.extend(other.postgres_held_scans);
        self.postgres_raw_sql_literal_scans
            .extend(other.postgres_raw_sql_literal_scans);
        self.postgres_dml |= other.postgres_dml;
        self.postgres_variants |= other.postgres_variants;
        self.postgres_exact_locations |= other.postgres_exact_locations;
        self.postgres_conflict_locations |= other.postgres_conflict_locations;
        self.postgres_bounds |= other.postgres_bounds;
        self.postgres_lock_inventory |= other.postgres_lock_inventory;
        self.postgres_lock_reason |= other.postgres_lock_reason;
        self.postgres_json_writes |= other.postgres_json_writes;
        self.postgres_duplicate_keyed_lookups |= other.postgres_duplicate_keyed_lookups;
        self.postgres_view_uses |= other.postgres_view_uses;
        self.postgres_grouping |= other.postgres_grouping;
        self.postgres_resolved_queries |= other.postgres_resolved_queries;
        self.postgres_index_probes |= other.postgres_index_probes;
        self.postgres_body_bounds |= other.postgres_body_bounds;
        self.postgres_fragments |= other.postgres_fragments;
        self.postgres_write_sql_include
            .extend(other.postgres_write_sql_include);
        self.postgres_write_sql_include.sort();
        self.postgres_write_sql_include.dedup();
        self.postgres_sql_include.extend(other.postgres_sql_include);
        self.postgres_sql_include.sort();
        self.postgres_sql_include.dedup();
        if !other.postgres_native_ratchet_scopes.is_empty() {
            Arc::make_mut(&mut self.postgres_native_ratchet_scopes)
                .extend(other.postgres_native_ratchet_scopes.iter().cloned());
        }
        self.legacy_ownerless_helper_paths
            .extend(other.legacy_ownerless_helper_paths);
        self.graph.include(other.graph);
        self.graph_context.include(other.graph_context);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
