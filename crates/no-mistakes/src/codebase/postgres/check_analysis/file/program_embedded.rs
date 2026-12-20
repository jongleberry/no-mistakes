use super::{CheckFactPlan, Path};
use crate::codebase::postgres::embedded::{extract_with_scope_demand, SqlProjectionDemand};

pub(crate) fn prepared_embedded_sql(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> Vec<(
    crate::codebase::postgres::EmbeddedSqlOptions,
    crate::codebase::postgres::EmbeddedSqlFileFacts,
)> {
    let mut scopes = Default::default();
    prepared_with_scopes(root, path, source, program, plan, &mut scopes)
}

pub(super) fn prepared_with_scopes(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
    scopes: &mut crate::codebase::postgres::embedded::scoped_bindings::PreparedScopes,
) -> Vec<(
    crate::codebase::postgres::EmbeddedSqlOptions,
    crate::codebase::postgres::EmbeddedSqlFileFacts,
)> {
    let mut profiles = plan.embedded_sql_options.clone();
    if plan.embedded_sql && profiles.is_empty() {
        profiles.push(crate::codebase::postgres::EmbeddedSqlOptions::default());
    }
    profiles.sort();
    profiles.dedup();
    let rel = crate::codebase::ts_source::relative_slash_path(root, path);
    profiles
        .into_iter()
        .map(|options| {
            let mut facts = extract_with_scope_demand(
                path,
                program,
                source,
                &options,
                SqlProjectionDemand {
                    head_calls_only: plan.embedded_sql_head_calls_only.contains(&options),
                    exact_sql_origins: plan.postgres_grouping,
                    ratchet_member_sql: plan.baseline_ratchet,
                    ..Default::default()
                },
                scopes.entry(options.clone()).or_insert_with(|| {
                    crate::codebase::postgres::embedded::scoped_bindings::collect(program, &options)
                }),
            );
            let scans = plan.embedded_sql_rule_ids.get(&options).map(Vec::as_slice);
            assign_unproven_rules(&mut facts, scans, &rel, source);
            if let Some(trust) = &mut facts.pending_relative.export_trust {
                assign_unproven_rules(&mut trust.facts, scans, &rel, source);
            }
            (options, facts)
        })
        .collect()
}

fn assign_unproven_rules(
    facts: &mut crate::codebase::postgres::EmbeddedSqlFileFacts,
    scans: Option<&[crate::codebase::postgres::EmbeddedSqlRuleScan]>,
    rel: &str,
    source: &str,
) {
    let Some(scans) = scans else {
        crate::codebase::postgres::retain_unproven_spans(facts, source);
        return;
    };
    let mut ids = Vec::new();
    for scan in scans {
        if scan.paths.includes(rel) && !ids.contains(&scan.rule_id) {
            ids.push(scan.rule_id.clone());
        }
    }
    if ids.is_empty() {
        facts.unproven_member_queries.clear();
        facts.record_unproven_spans = false;
        return;
    }
    facts.postgres_rule_ids = ids;
    crate::codebase::postgres::retain_unproven_spans(facts, source);
}
