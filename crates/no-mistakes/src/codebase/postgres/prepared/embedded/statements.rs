//! Statement records of one file, shared by the executor profiles that agree on them.
use super::demand::ProfileDemand;
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres::statement_facts::SqlLocationDemand;
use crate::codebase::postgres::statements::StatementPolicySources;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions, SqlStatementFileFacts};
use no_mistakes_postgres_engine::embedded_dml::{embedded_call_facts_with_policy, CallFactInputs};
use std::sync::Arc;

/// Every input of the projection that can differ between profiles of one plan.
#[derive(Clone, Copy, PartialEq)]
struct Request {
    variants_only: bool,
    locations: SqlLocationDemand,
    lookup_steps: bool,
    plan_queries: bool,
    bounds: bool,
    grouping: bool,
}

/// Projections of one file. Most profiles recover the same calls, so the
/// records are parsed and kept once.
#[derive(Default)]
pub(super) struct FileStatements<'a>(
    Vec<(CallFactInputs<'a>, Request, Arc<Vec<SqlStatementFileFacts>>)>,
);

impl<'a> FileStatements<'a> {
    /// `retained` is `file` when the shared facts own it for the whole pass.
    pub(super) fn project(
        &mut self,
        file: &EmbeddedSqlFileFacts,
        retained: Option<&'a EmbeddedSqlFileFacts>,
        plan: &CheckFactPlan,
        profile: &EmbeddedSqlOptions,
        projection: &ProfileDemand,
        locations: SqlLocationDemand,
    ) -> Arc<Vec<SqlStatementFileFacts>> {
        let request = Request {
            variants_only: projection.variants_only,
            locations,
            lookup_steps: profile.track_lookup_key_bindings,
            plan_queries: projection.collect_plan_queries,
            bounds: projection.bounds,
            grouping: projection.grouping,
        };
        let inputs = CallFactInputs::from(file);
        if let Some((_, _, shared)) = self
            .0
            .iter()
            .find(|(other, asked, _)| *asked == request && *other == inputs)
        {
            return Arc::clone(shared);
        }
        let statements = Arc::new(collect(inputs, plan, request));
        if let Some(retained) = retained {
            self.0
                .push((retained.into(), request, Arc::clone(&statements)));
        }
        statements
    }
}

fn collect(
    inputs: CallFactInputs<'_>,
    plan: &CheckFactPlan,
    request: Request,
) -> Vec<SqlStatementFileFacts> {
    let observer = crate::diagnostics::current();
    if let Some(observer) = &observer {
        observer.increment("postgres.prepared.statement_projections", 1);
    }
    let statements = embedded_call_facts_with_policy(
        inputs,
        request.bounds,
        request.variants_only,
        request.locations,
        StatementPolicySources {
            collect_lock_inventory: plan.postgres_lock_inventory,
            collect_json_writes: plan.postgres_json_writes,
            collect_duplicate_keyed_lookups: plan.postgres_duplicate_keyed_lookups,
            collect_view_uses: plan.postgres_view_uses,
            collect_resolved_queries: plan.postgres_resolved_queries,
            collect_index_probes: plan.postgres_index_probes,
            collect_body_bounds: request.bounds && plan.postgres_body_bounds,
            collect_lookup_steps: request.lookup_steps,
            collect_plan_queries: request.plan_queries,
            collect_grouping: request.grouping,
            ..Default::default()
        },
    );
    if let Some(observer) = &observer {
        observer.increment(
            "postgres.prepared.statement_records",
            statements.len() as u64,
        );
    }
    statements
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_reuse_tests;
