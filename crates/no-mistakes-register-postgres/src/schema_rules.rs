use crate::{
    postgres_array_columns, postgres_bounded_statements, postgres_catalog_counts,
    postgres_column_check_constraints, postgres_column_naming, postgres_column_requires_trigger,
    postgres_conflict_ordering, postgres_constraint_validate, postgres_duplicate_function_body,
    postgres_explicit_columns, postgres_finite_text_columns, postgres_fk_index,
    postgres_generated_column_predicates, postgres_grouping_not_aggregation,
    postgres_idempotent_insert, postgres_identifier_length, postgres_indexed_predicates,
    postgres_json_relation_ids, postgres_key_column_types, postgres_lock_inventory,
    postgres_lock_ordering, postgres_lock_reason, postgres_lock_written_rows_only,
    postgres_materialized_view_shape, postgres_no_add_column, postgres_no_duplicate_keyed_lookups,
    postgres_no_generated_column_writes, postgres_no_offset, postgres_no_test_state_mutation,
    postgres_no_transformed_uuid_predicates, postgres_object_naming, postgres_polymorphic_target,
    postgres_redundant_index, postgres_relational_storage, postgres_require_fk_on_delete,
    postgres_require_named_constraints, postgres_require_query_annotation,
    postgres_required_comments, postgres_required_predicates, postgres_sql_shape_policy,
    postgres_sql_statement_policy, postgres_status_with_lifecycle_timestamps, postgres_table_shape,
};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::rule_set::PostgresFilesystemRequest;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

macro_rules! dispatch_rules {
    ($rule_id:expr, $root:expr, $config:expr, $files:expr, $sources:expr, $facts:expr; $($rule:ident),+ $(,)?) => {
        match $rule_id {
            $(
                $rule::RULE_ID => Some(match $facts {
                    Some(facts) => $rule::check_with_files_sources_and_facts(
                        $root, $config, $files, $sources, facts,
                    ),
                    None => $rule::check_with_files_and_sources($root, $config, $files, $sources),
                }),
            )+
            _ => None,
        }
    };
}

pub(crate) fn run_filesystem(
    request: PostgresFilesystemRequest<'_>,
) -> Option<Result<Vec<RuleFinding>>> {
    if request.rule_id == crate::postgres_explain_write_rollback::RULE_ID {
        return Some(
            crate::postgres_explain_write_rollback::diagnostics_with_files_sources_and_facts(
                request.root,
                request.config,
                request.files,
                request.sources,
                request.facts,
                false,
            )
            .map(|diagnostics| diagnostics.findings),
        );
    }
    if request.rule_id == postgres_lock_reason::RULE_ID {
        return crate::embedded_rules::run_diagnostics(request)
            .map(|result| result.map(|diagnostics| diagnostics.findings));
    }
    let PostgresFilesystemRequest {
        rule_id,
        root,
        config,
        files,
        sources,
        facts,
        import_scope,
        ..
    } = request;
    let result = if rule_id == postgres_sql_statement_policy::RULE_ID {
        postgres_sql_statement_policy::run_in_scope(
            root,
            config,
            files,
            sources,
            facts,
            import_scope,
        )
    } else {
        dispatch_registered_rule(rule_id, root, config, files, sources, facts)?
    };
    Some(result.and_then(|mut findings| {
        // This advisory judges literal JSON writes only; opaque SQL is explicitly out of scope.
        if rule_id != postgres_json_relation_ids::RULE_ID
            && no_mistakes_core::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS
                .contains(&rule_id)
        {
            if let Some(facts) = facts {
                findings.extend(
                    no_mistakes_core::codebase::rules::postgres_undeclared_executors::check(
                        root, config, rule_id, files, facts,
                    )?,
                );
            }
            findings.extend(
                no_mistakes_core::codebase::rules::postgres_unmatched_executors::check(
                    root, config, rule_id, files, sources, facts,
                )?,
            );
            findings.sort();
        }
        Ok(findings)
    }))
}

fn dispatch_registered_rule(
    rule_id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
) -> Option<Result<Vec<RuleFinding>>> {
    dispatch_rules!(
        rule_id, root, config, files, sources, facts;
        postgres_array_columns,
        postgres_bounded_statements,
        postgres_catalog_counts,
        postgres_column_check_constraints,
        postgres_column_naming,
        postgres_column_requires_trigger,
        postgres_conflict_ordering,
        postgres_constraint_validate,
        postgres_duplicate_function_body,
        postgres_explicit_columns,
        postgres_finite_text_columns,
        postgres_fk_index,
        postgres_generated_column_predicates,
        postgres_grouping_not_aggregation,
        postgres_idempotent_insert,
        postgres_identifier_length,
        postgres_indexed_predicates,
        postgres_json_relation_ids,
        postgres_key_column_types,
        postgres_lock_inventory,
        postgres_lock_ordering,
        postgres_lock_written_rows_only,
        postgres_materialized_view_shape,
        postgres_no_add_column,
        postgres_no_duplicate_keyed_lookups,
        postgres_no_generated_column_writes,
        postgres_no_offset,
        postgres_no_test_state_mutation,
        postgres_no_transformed_uuid_predicates,
        postgres_object_naming,
        postgres_polymorphic_target,
        postgres_redundant_index,
        postgres_relational_storage,
        postgres_require_fk_on_delete,
        postgres_require_named_constraints,
        postgres_require_query_annotation,
        postgres_required_comments,
        postgres_required_predicates,
        postgres_sql_shape_policy,
        postgres_status_with_lifecycle_timestamps,
        postgres_table_shape,
    )
}
